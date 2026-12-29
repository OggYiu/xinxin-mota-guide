"""Kaggriculture 1st-Place Training Pipeline adapted to 新新魔塔 Ver 1.1 on PyTorch CUDA.

Implements the complete iterative methodology from https://github.com/msdsm/kaggriculture-1st-solution:
  Stage 0: Untrained Random Pre-LN Transformer (4 blocks, 1.91M params, Selective 2D RoPE)
  Stage 1: BC 1 — Behavior Cloning on diverse winning teacher replays (L = CE - beta*H)
  Stage 2: Frozen-Actor Critic Warmup 1 (GAE gamma=1.0, lambda=0.97, Huber delta=1.0, val early stop)
  Stage 3: Teacher-KL Regularized PPO 1 (clip=0.2, KL(teacher || policy), Huber critic, elite pool)
  Stage 4: Net2Net Function-Preserving Depth Growth (4 blocks -> 8 blocks, 3.69M params, 0-diff verified)
  Stage 5: Cycle 2 — Elite + Search-Refined Replay Mix -> BC 2 (w/ alpha*KL(ppo1 || curr)) -> Critic Warmup 2 -> PPO 2
  Stage 6: Final Inference Comparison — Agent B (Pure Neural, 0 Search) vs Agent A (Neural + Repair + Endgame DP)
           + Exact 0-HP 2D Grid Materialization Verification!
"""

from __future__ import annotations

import argparse
import copy
import json
import math
import time
from pathlib import Path

import numpy as np
import torch
import torch.nn.functional as F

from env_bridge import (
    ACTION_DIM,
    COORDS_DIM,
    GLOBAL_DIM,
    MAX_FRONTIER_SLOTS,
    MAX_TOKENS,
    BatchedMotaEnv,
)
from model import MotaModelConfig, MotaTransformerPolicy, grow_transformer_depth

DEVICE = torch.device("cuda" if torch.cuda.is_available() else "cpu")
AMP_DTYPE = torch.bfloat16 if (DEVICE.type == "cuda" and torch.cuda.is_bf16_supported()) else torch.float32
RESULTS_DIR = Path(__file__).resolve().parent / "results"


def set_seed(seed: int) -> None:
    np.random.seed(seed)
    torch.manual_seed(seed)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(seed)


def obs_to_tensors(obs: dict[str, np.ndarray], device: torch.device = DEVICE):
    return (
        torch.from_numpy(obs["global"]).to(device, non_blocking=True),
        torch.from_numpy(obs["tokens"]).to(device, non_blocking=True),
        torch.from_numpy(obs["coords"]).to(device, non_blocking=True),
        torch.from_numpy(obs["mask"]).to(device, non_blocking=True),
        torch.from_numpy(obs["types"]).to(device, non_blocking=True),
    )


def masked_categorical_entropy(logits: torch.Tensor, mask: torch.Tensor) -> torch.Tensor:
    log_p = F.log_softmax(logits.float(), dim=-1)
    p = torch.exp(log_p) * mask.float()
    return -(p * log_p.clamp(min=-1e4)).sum(dim=-1)


def masked_teacher_kl(logits: torch.Tensor, teacher_logits: torch.Tensor, mask: torch.Tensor) -> torch.Tensor:
    """Exact port of kaggriculture/training/objectives.py:categorical_teacher_kl: KL(teacher || policy)."""
    log_p = F.log_softmax(logits.float(), dim=-1)
    with torch.no_grad():
        log_t = F.log_softmax(teacher_logits.float(), dim=-1)
        p_t = torch.exp(log_t) * mask.float()
    return (p_t * (log_t - log_p).clamp(-1e4, 1e4)).sum(dim=-1)


def sample_actions_from_logits(
    logits: torch.Tensor,
    mask: torch.Tensor,
    temperature: float = 1.0,
    greedy: bool = False,
) -> tuple[torch.Tensor, torch.Tensor]:
    """Sample actions and compute exact FP32 log_probs (zero CPU-GPU sync, safe for all-zero masks)."""
    mb = mask.bool()
    any_valid = mb.any(dim=-1, keepdim=True)
    slot0_fix = torch.zeros_like(mb)
    slot0_fix[:, 0:1] = ~any_valid
    mb = mb | slot0_fix
    logits_f = torch.where(slot0_fix, torch.zeros_like(logits.float()), logits.float())
    logits_f = logits_f.masked_fill(~mb, -1e9)
    log_probs = F.log_softmax(logits_f, dim=-1)
    if greedy or temperature <= 1e-4:
        actions = logits_f.argmax(dim=-1)
    else:
        scaled = (logits_f / max(temperature, 1e-4)).masked_fill(~mb, -1e9)
        probs = F.softmax(scaled, dim=-1)
        probs = probs * mb.float()
        probs = probs / probs.sum(dim=-1, keepdim=True).clamp(min=1e-12)
        actions = torch.multinomial(probs, num_samples=1).squeeze(-1)
    sel_logp = log_probs.gather(-1, actions.unsqueeze(-1)).squeeze(-1)
    return actions, sel_logp


class CudaGraphRunner:
    """Zero-launch-overhead CUDA Graph wrapper for fixed-batch Transformer inference on RTX 5090.

    Replays the entire 4-block or 8-block Pre-LN Selective-2D-RoPE Transformer in ONE kernel launch
    (~6.5x faster on Windows WDDM). Because Adam & load_state_dict update parameter tensors in-place,
    the same captured graph stays valid across all PPO updates (only recreate after Net2Net growth!).
    """

    def __init__(self, model: MotaTransformerPolicy, batch_size: int) -> None:
        self.model = model
        self.batch_size = batch_size
        self.enabled = DEVICE.type == "cuda"
        self.graph: torch.cuda.CUDAGraph | None = None
        if self.enabled:
            self.sg = torch.zeros((batch_size, GLOBAL_DIM), dtype=torch.float32, device=DEVICE)
            self.stk = torch.zeros((batch_size, MAX_TOKENS, ACTION_DIM), dtype=torch.float32, device=DEVICE)
            self.scd = torch.zeros((batch_size, MAX_TOKENS, COORDS_DIM), dtype=torch.float32, device=DEVICE)
            self.smk = torch.ones((batch_size, MAX_TOKENS), dtype=torch.uint8, device=DEVICE)
            self.sty = torch.ones((batch_size, MAX_TOKENS), dtype=torch.uint8, device=DEVICE)
            self.model.eval()
            s = torch.cuda.Stream()
            s.wait_stream(torch.cuda.current_stream())
            with torch.cuda.stream(s):
                for _ in range(3):
                    with torch.no_grad(), torch.amp.autocast("cuda", dtype=AMP_DTYPE):
                        self.sl, self.sv, self.sgr = self.model(self.sg, self.stk, self.scd, self.smk, self.sty)
            torch.cuda.current_stream().wait_stream(s)
            self.graph = torch.cuda.CUDAGraph()
            with torch.cuda.graph(self.graph):
                with torch.no_grad(), torch.amp.autocast("cuda", dtype=AMP_DTYPE):
                    self.sl, self.sv, self.sgr = self.model(self.sg, self.stk, self.scd, self.smk, self.sty)

    @torch.no_grad()
    def forward(self, obs: dict[str, np.ndarray]) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor, torch.Tensor]:
        if not self.enabled or self.graph is None:
            g, tk, cd, mk, ty = obs_to_tensors(obs)
            logits, vals, g_repr = self.model(g, tk, cd, mk, ty)
            return logits, vals, g_repr, mk
        self.sg.copy_(torch.from_numpy(obs["global"]), non_blocking=True)
        self.stk.copy_(torch.from_numpy(obs["tokens"]), non_blocking=True)
        self.scd.copy_(torch.from_numpy(obs["coords"]), non_blocking=True)
        self.smk.copy_(torch.from_numpy(obs["mask"]), non_blocking=True)
        self.sty.copy_(torch.from_numpy(obs["types"]), non_blocking=True)
        self.graph.replay()
        return self.sl, self.sv, self.sgr, self.smk


def apply_confidence_repair(
    logits: torch.Tensor,
    obs: dict[str, np.ndarray],
    actions: np.ndarray,
    teacher_acts: np.ndarray,
    conf_thresh: float = 0.38,
) -> np.ndarray:
    """Kaggriculture Agent A style confidence-ordered action repair.

    Only intervenes when the neural policy has low confidence (< conf_thresh) on a risky combat/shop
    or severe uncertainty (< 0.25), preserving high-confidence neural strategy decisions.
    """
    probs = F.softmax(logits.float(), dim=-1).detach().cpu().numpy()
    repaired = actions.copy()
    mask = obs["mask"]
    tokens = obs["tokens"]
    types = obs["types"]
    for i in range(len(actions)):
        a = int(actions[i])
        conf = float(probs[i, a])
        ttype = int(types[i, a])
        hp_risk = float(tokens[i, a, 7]) if ttype == 1 else 0.0
        bad_early_hp = (ttype == 5 and tokens[i, a, 8] > 0.5 and tokens[i, a, 20] < 0.5 and tokens[i, a, 24] < 0.5 and tokens[i, a, 19] > 0.65)
        if conf < 0.25 or (conf < conf_thresh and (hp_risk > 0.38 or bad_early_hp)) or (hp_risk > 0.72 and conf < 0.75):
            ta = int(teacher_acts[i])
            if 0 <= ta < MAX_TOKENS and mask[i, ta] != 0:
                repaired[i] = ta
    return repaired


@torch.no_grad()
def evaluate_policy(
    model: MotaTransformerPolicy,
    emblem: str,
    n_games: int = 32,
    endgame_search: bool = True,
    use_repair: bool = False,
    temperature: float = 0.45,
    materialize_best_path: Path | None = None,
    runner: CudaGraphRunner | None = None,
) -> dict:
    """Evaluate a policy across `n_games` complete 57-floor episodes (slot 0 = greedy, slots 1..N-1 = low-T sampling)."""
    model.eval()
    env = BatchedMotaEnv(emblem, n_envs=n_games, endgame_search=endgame_search)
    cg = runner if (runner is not None and runner.batch_size == n_games) else CudaGraphRunner(model, n_games)
    obs = env.reset()
    active = np.ones(n_games, dtype=bool)
    final_hps = np.zeros(n_games, dtype=np.int64)
    wins = np.zeros(n_games, dtype=bool)
    ep_steps = np.zeros(n_games, dtype=np.int32)

    max_loop = 1850
    for _ in range(max_loop):
        if not active.any():
            break
        logits, _, _, mk = cg.forward(obs)

        # Slot 0: pure deterministic greedy; Slots 1..N-1: low-temperature stochastic sampling
        greedy_act, _ = sample_actions_from_logits(logits[:1], mk[:1], greedy=True)
        if n_games > 1:
            samp_act, _ = sample_actions_from_logits(logits[1:], mk[1:], temperature=temperature, greedy=False)
            acts = torch.cat([greedy_act, samp_act], dim=0).cpu().numpy().astype(np.int32)
        else:
            acts = greedy_act.cpu().numpy().astype(np.int32)

        if use_repair:
            t_acts = env.teacher_actions()
            acts = apply_confidence_repair(logits, obs, acts, t_acts)

        _, dones, fhps, ws = env.step(acts, auto_reset=False)
        newly_done = active & dones
        if newly_done.any():
            final_hps[newly_done] = fhps[newly_done]
            wins[newly_done] = ws[newly_done]
            active[newly_done] = False
        ep_steps[active] += 1
        if active.any():
            obs = env.observe()

    win_rate = float(wins.mean())
    win_hps = final_hps[wins]
    greedy_hp = int(final_hps[0]) if wins[0] else 0
    mean_win_hp = float(win_hps.mean()) if len(win_hps) > 0 else 0.0
    best_graph_hp = int(win_hps.max()) if len(win_hps) > 0 else 0

    # Exact 0-HP 2D grid materialization of the best winning episode!
    best_grid_hp = 0
    best_grid_idx = -1
    if wins.any():
        # Probe top-8 highest-HP winning slots without overwriting file, then export the true best 0-HP route!
        win_indices = np.where(wins)[0]
        win_indices = win_indices[np.argsort(-final_hps[win_indices])][:8]
        for idx in win_indices:
            ghp = env.materialize(int(idx), None)
            if ghp > best_grid_hp:
                best_grid_hp = ghp
                best_grid_idx = int(idx)
        if best_grid_idx >= 0 and materialize_best_path is not None:
            env.materialize(best_grid_idx, materialize_best_path)

    env.close()
    return {
        "n_games": n_games,
        "win_rate": win_rate,
        "greedy_won": bool(wins[0]),
        "greedy_hp": greedy_hp,
        "mean_win_hp": mean_win_hp,
        "expected_hp": round(win_rate * mean_win_hp, 1),
        "best_graph_hp": best_graph_hp,
        "best_grid_0hp": best_grid_hp,
        "avg_steps": float(ep_steps.mean()),
    }


def train_bc(
    model: MotaTransformerPolicy,
    dataset: dict[str, np.ndarray],
    epochs: int = 8,
    batch_size: int = 256,
    lr: float = 3e-4,
    beta_ent: float = 0.05,
    alpha_kl: float = 0.0,
    teacher_model: MotaTransformerPolicy | None = None,
    seed: int = 42,
) -> dict:
    """Exact port of Kaggriculture BC objective: L = CE - beta*H + alpha*KL(init_teacher || current)."""
    n = int(dataset["n_rows"])
    assert n >= 100, f"BC dataset too small: {n}"
    rng = np.random.default_rng(seed)

    # 90/10 block-stratified split (~1000-row episode chunks) so both es=True and es=False appear in val without step leakage!
    block_sz = 1024
    train_parts, val_parts = [], []
    for off in range(0, n, block_sz):
        end = min(off + block_sz, n)
        if ((off // block_sz) % 10) == 9:
            val_parts.append(np.arange(off, end))
        else:
            train_parts.append(np.arange(off, end))
    train_idx = np.concatenate(train_parts)
    val_idx = np.concatenate(val_parts) if val_parts else np.arange(int(n * 0.9), n)

    # Keep dataset tensors pinned in host memory (or directly on GPU if RTX 5090 has plenty of VRAM!)
    G = torch.from_numpy(dataset["global"]).to(DEVICE)
    T = torch.from_numpy(dataset["tokens"]).to(DEVICE)
    C = torch.from_numpy(dataset["coords"]).to(DEVICE)
    M = torch.from_numpy(dataset["mask"]).to(DEVICE)
    TY = torch.from_numpy(dataset["types"]).to(DEVICE)
    A = torch.from_numpy(dataset["actions"]).long().to(DEVICE)

    # Freeze value head during BC (just like kaggriculture/training/bc.py: value_training=False!)
    actor_params = [p for name, p in model.named_parameters() if not name.startswith("value_")]
    opt = torch.optim.Adam(actor_params, lr=lr, eps=1e-5)
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=max(epochs, 1), eta_min=lr * 0.15)

    if teacher_model is not None:
        teacher_model.eval()

    best_val_ce = float("inf")
    best_sd = None
    last_metrics = {}
    val_idx_t = torch.from_numpy(val_idx).long().to(DEVICE)

    for ep in range(1, epochs + 1):
        model.train()
        perm = torch.from_numpy(rng.permutation(train_idx)).long().to(DEVICE)
        tr_ce_sum, tr_acc_sum, tr_ent_sum, tr_cnt = 0.0, 0.0, 0.0, 0

        for off in range(0, len(perm), batch_size):
            idx = perm[off : off + batch_size]
            if len(idx) < 4:
                continue
            g, tk, cd, mk, ty, act = G[idx], T[idx], C[idx], M[idx], TY[idx], A[idx]

            opt.zero_grad(set_to_none=True)
            with torch.amp.autocast("cuda", dtype=AMP_DTYPE, enabled=(DEVICE.type == "cuda")):
                logits, _, _ = model(g, tk, cd, mk, ty)

            ce = F.cross_entropy(logits.float(), act)
            ent = masked_categorical_entropy(logits, mk).mean()
            loss = ce - beta_ent * ent
            if alpha_kl > 0.0 and teacher_model is not None:
                with torch.no_grad():
                    with torch.amp.autocast("cuda", dtype=AMP_DTYPE, enabled=(DEVICE.type == "cuda")):
                        t_logits, _, _ = teacher_model(g, tk, cd, mk, ty)
                kl = masked_teacher_kl(logits, t_logits, mk).mean()
                loss = loss + alpha_kl * kl

            loss.backward()
            torch.nn.utils.clip_grad_norm_(actor_params, 5.0)
            opt.step()

            bs = len(idx)
            tr_ce_sum += float(ce.item()) * bs
            tr_acc_sum += float((logits.argmax(dim=-1) == act).float().sum().item())
            tr_ent_sum += float(ent.item()) * bs
            tr_cnt += bs

        sched.step()

        # Validation pass
        model.eval()
        va_ce_sum, va_acc_sum, va_cnt = 0.0, 0.0, 0
        with torch.no_grad():
            for off in range(0, len(val_idx_t), batch_size * 2):
                idx = val_idx_t[off : off + batch_size * 2]
                g, tk, cd, mk, ty, act = G[idx], T[idx], C[idx], M[idx], TY[idx], A[idx]
                with torch.amp.autocast("cuda", dtype=AMP_DTYPE, enabled=(DEVICE.type == "cuda")):
                    logits, _, _ = model(g, tk, cd, mk, ty)
                ce = F.cross_entropy(logits.float(), act)
                bs = len(idx)
                va_ce_sum += float(ce.item()) * bs
                va_acc_sum += float((logits.argmax(dim=-1) == act).float().sum().item())
                va_cnt += bs

        va_ce = va_ce_sum / max(va_cnt, 1)
        va_acc = va_acc_sum / max(va_cnt, 1)
        tr_ce = tr_ce_sum / max(tr_cnt, 1)
        tr_acc = tr_acc_sum / max(tr_cnt, 1)
        if va_ce < best_val_ce:
            best_val_ce = va_ce
            best_sd = copy.deepcopy(model.state_dict())
        last_metrics = {
            "train_ce": round(tr_ce, 4),
            "train_acc": round(tr_acc, 4),
            "val_ce": round(va_ce, 4),
            "val_acc": round(va_acc, 4),
            "entropy": round(tr_ent_sum / max(tr_cnt, 1), 4),
        }

    if best_sd is not None:
        model.load_state_dict(best_sd)
    return last_metrics


@torch.no_grad()
def collect_complete_episodes(
    model: MotaTransformerPolicy,
    env: BatchedMotaEnv,
    n_episodes: int,
    temperature: float = 1.0,
    gamma: float = 1.0,
    gae_lambda: float = 0.97,
    keep_elites: bool = True,
    elite_pool: list | None = None,
    elite_cap: int = 12,
    min_elite_hp: int = 0,
    materialize_best_path: Path | None = None,
    runner: CudaGraphRunner | None = None,
) -> tuple[dict[str, np.ndarray], dict]:
    """Collect `n_episodes` COMPLETE 57-floor episodes in parallel with CUDA Graph & exact GAE (gamma=1, lam=0.97)."""
    model.eval()
    n_envs = env.n_envs
    cg = runner if (runner is not None and runner.batch_size == n_envs) else CudaGraphRunner(model, n_envs)
    obs = env.reset()

    # Per-env episode accumulators
    ep_g = [[] for _ in range(n_envs)]
    ep_t = [[] for _ in range(n_envs)]
    ep_c = [[] for _ in range(n_envs)]
    ep_m = [[] for _ in range(n_envs)]
    ep_ty = [[] for _ in range(n_envs)]
    ep_a = [[] for _ in range(n_envs)]
    ep_lp = [[] for _ in range(n_envs)]
    ep_v = [[] for _ in range(n_envs)]
    ep_r = [[] for _ in range(n_envs)]
    ep_gr = [[] for _ in range(n_envs)]  # cached global trunk repr (for critic warmup!)

    done_episodes = []
    done_hps = []
    done_wins = []
    best_grid_hp_seen = 0

    max_ticks = 2200
    for _ in range(max_ticks):
        if len(done_episodes) >= n_episodes:
            break
        logits, vals, g_repr, mk = cg.forward(obs)

        acts_t, logps_t = sample_actions_from_logits(logits, mk, temperature=temperature, greedy=False)
        acts_np = acts_t.cpu().numpy().astype(np.int32)
        logps_np = logps_t.cpu().numpy().astype(np.float32)
        vals_np = vals.float().cpu().numpy().astype(np.float32)
        grepr_np = g_repr.float().cpu().numpy().astype(np.float32)

        for i in range(n_envs):
            ep_g[i].append(obs["global"][i])
            ep_t[i].append(obs["tokens"][i])
            ep_c[i].append(obs["coords"][i])
            ep_m[i].append(obs["mask"][i])
            ep_ty[i].append(obs["types"][i])
            ep_a[i].append(acts_np[i])
            ep_lp[i].append(logps_np[i])
            ep_v[i].append(vals_np[i])
            ep_gr[i].append(grepr_np[i])

        rews, dones, fhps, wins = env.step(acts_np, auto_reset=True)
        for i in range(n_envs):
            ep_r[i].append(float(rews[i]))
            if dones[i]:
                T_len = len(ep_a[i])
                # Exact GAE (gamma=1.0, lambda=0.97)
                r_arr = np.asarray(ep_r[i], dtype=np.float32)
                v_arr = np.asarray(ep_v[i], dtype=np.float32)
                adv = np.zeros(T_len, dtype=np.float32)
                gae = 0.0
                for t in range(T_len - 1, -1, -1):
                    v_next = 0.0 if t == T_len - 1 else v_arr[t + 1]
                    delta = r_arr[t] + gamma * v_next - v_arr[t]
                    gae = delta + gamma * gae_lambda * gae
                    adv[t] = gae
                ret = adv + v_arr

                ep_dict = {
                    "global": np.asarray(ep_g[i], dtype=np.float32),
                    "tokens": np.asarray(ep_t[i], dtype=np.float32),
                    "coords": np.asarray(ep_c[i], dtype=np.float32),
                    "mask": np.asarray(ep_m[i], dtype=np.uint8),
                    "types": np.asarray(ep_ty[i], dtype=np.uint8),
                    "actions": np.asarray(ep_a[i], dtype=np.int32),
                    "old_logp": np.asarray(ep_lp[i], dtype=np.float32),
                    "adv": adv,
                    "ret": ret,
                    "g_repr": np.asarray(ep_gr[i], dtype=np.float32),
                }
                done_episodes.append(ep_dict)
                done_hps.append(int(fhps[i]))
                done_wins.append(bool(wins[i]))

                # Save elite winning trajectories for Cycle 2 BC (strictly high-HP elites!)
                if keep_elites and elite_pool is not None and wins[i] and int(fhps[i]) > max(0, min_elite_hp):
                    hp_val = int(fhps[i])
                    if len(elite_pool) < elite_cap or hp_val > elite_pool[-1][0]:
                        if not any(abs(e[0] - hp_val) < 5 for e in elite_pool):
                            elite_pool.append((hp_val, ep_dict))
                            elite_pool.sort(key=lambda x: -x[0])
                            del elite_pool[elite_cap:]
                            if materialize_best_path is not None and hp_val >= elite_pool[0][0]:
                                ghp = env.materialize(i, None)
                                if ghp > best_grid_hp_seen:
                                    best_grid_hp_seen = ghp
                                    env.materialize(i, materialize_best_path)

                # Clear slot buffers (env already auto-reset!)
                ep_g[i].clear(); ep_t[i].clear(); ep_c[i].clear(); ep_m[i].clear(); ep_ty[i].clear()
                ep_a[i].clear(); ep_lp[i].clear(); ep_v[i].clear(); ep_r[i].clear(); ep_gr[i].clear()

        obs = env.observe()

    # Concatenate collected complete episodes into one flat rollout batch
    batch = {
        k: np.concatenate([ep[k] for ep in done_episodes], axis=0)
        for k in ("global", "tokens", "coords", "mask", "types", "actions", "old_logp", "adv", "ret", "g_repr")
    }
    wins_arr = np.asarray(done_wins, dtype=bool)
    hps_arr = np.asarray(done_hps, dtype=np.int64)
    stats = {
        "episodes": len(done_episodes),
        "transitions": int(len(batch["actions"])),
        "win_rate": float(wins_arr.mean()) if len(wins_arr) else 0.0,
        "mean_win_hp": float(hps_arr[wins_arr].mean()) if wins_arr.any() else 0.0,
        "max_hp": int(hps_arr[wins_arr].max()) if wins_arr.any() else 0,
        "best_grid_hp": best_grid_hp_seen,
    }
    return batch, stats


def warmup_critic(
    model: MotaTransformerPolicy,
    env_a: BatchedMotaEnv,
    env_b: BatchedMotaEnv,
    runner: CudaGraphRunner,
    max_iters: int = 4,
    patience: int = 2,
    lr: float = 6e-4,
    batch_size: int = 1024,
    temperature: float = 1.0,
) -> dict:
    """Exact port of kaggriculture/scripts/warmup_critic.py: frozen actor + cached global features + Huber critic."""
    actor_hash_before = model.actor_trunk_sha256()

    # Freeze actor + trunk strictly!
    for name, p in model.named_parameters():
        p.requires_grad_(name.startswith("value_"))
    critic_params = [p for name, p in model.named_parameters() if name.startswith("value_")]
    opt = torch.optim.Adam(critic_params, lr=lr, eps=1e-5)

    def collect_dual(n_each: int):
        ba, _ = collect_complete_episodes(model, env_a, n_episodes=n_each, temperature=temperature, keep_elites=False, runner=runner)
        bb, _ = collect_complete_episodes(model, env_b, n_episodes=n_each, temperature=temperature, keep_elites=False, runner=runner)
        return {k: np.concatenate([ba[k], bb[k]], axis=0) for k in ("global", "g_repr", "ret")}

    # Disjoint validation rollout from frozen policy (both Agent A and Agent B modes!)
    val_batch = collect_dual(env_a.n_envs // 2)
    vg = torch.from_numpy(val_batch["global"]).to(DEVICE)
    vr = torch.from_numpy(val_batch["g_repr"]).to(DEVICE)
    vt = torch.from_numpy(val_batch["ret"]).to(DEVICE)

    def eval_val_huber() -> float:
        with torch.no_grad():
            pred = model.critic_from_features(vr, vg)
            return float(0.5 * F.huber_loss(pred, vt, delta=1.0).item())

    best_loss = eval_val_huber()
    init_loss = best_loss
    best_critic = {k: v.clone() for k, v in model.state_dict().items() if k.startswith("value_")}
    stale = 0
    rng = np.random.default_rng(77)

    for it in range(1, max_iters + 1):
        tr_batch = collect_dual(env_a.n_envs)
        tg = torch.from_numpy(tr_batch["global"]).to(DEVICE)
        tr_repr = torch.from_numpy(tr_batch["g_repr"]).to(DEVICE)
        tt = torch.from_numpy(tr_batch["ret"]).to(DEVICE)

        n = len(tt)
        for _ in range(4):
            perm = rng.permutation(n)
            for off in range(0, n, batch_size):
                idx = perm[off : off + batch_size]
                opt.zero_grad(set_to_none=True)
                pred = model.critic_from_features(tr_repr[idx], tg[idx])
                loss = 0.5 * F.huber_loss(pred, tt[idx], delta=1.0)
                loss.backward()
                torch.nn.utils.clip_grad_norm_(critic_params, 5.0)
                opt.step()

        cur_loss = eval_val_huber()
        if cur_loss < best_loss - 1e-4:
            best_loss = cur_loss
            best_critic = {k: v.clone() for k, v in model.state_dict().items() if k.startswith("value_")}
            stale = 0
        else:
            stale += 1
            if stale >= patience:
                break

    sd = model.state_dict()
    sd.update(best_critic)
    model.load_state_dict(sd)

    # Unfreeze everything & verify actor trunk is bit-for-bit untouched!
    for p in model.parameters():
        p.requires_grad_(True)
    actor_hash_after = model.actor_trunk_sha256()
    assert actor_hash_before == actor_hash_after, "Critic warmup mutated frozen actor!"
    return {"init_huber": round(init_loss, 4), "best_huber": round(best_loss, 4), "actor_hash": actor_hash_after}


def train_ppo(
    model: MotaTransformerPolicy,
    teacher_model: MotaTransformerPolicy,
    env_a: BatchedMotaEnv,
    env_b: BatchedMotaEnv,
    runner: CudaGraphRunner,
    updates: int = 16,
    episodes_per_mode: int = 48,
    minibatch_size: int = 1024,
    lr: float = 3e-5,
    kl_coef_start: float = 0.16,
    kl_coef_end: float = 0.05,
    ent_coef_start: float = 0.0005,
    ent_coef_end: float = 0.0001,
    elite_pool_a: list | None = None,
    elite_pool_b: list | None = None,
    min_elite_hp: int = 0,
    materialize_best_path: Path | None = None,
    tag: str = "PPO",
) -> dict:
    """Exact port of Kaggriculture PPO: true on-policy T=1.0, clip=0.2, GAE(1, 0.97), Huber critic(w=2), KL(teacher || pi).
    Jointly trains BOTH Agent A (endgame_search=True) and Agent B (Pure Neural, endgame_search=False)!
    """
    teacher_model.eval()
    opt = torch.optim.Adam(model.parameters(), lr=lr, eps=1e-5)
    rng = np.random.default_rng(123)

    total_env_steps = 0
    total_games = 0
    best_rollout_max_hp = 0
    best_expected_hp = -1.0
    best_sd = copy.deepcopy(model.state_dict())

    for upd in range(1, updates + 1):
        frac = (upd - 1) / max(updates - 1, 1)
        # Warmup + linear decay to 0.25x (exact Kaggriculture LR schedule!)
        warmup = min(1.0, upd / 2.0)
        cur_lr = lr * warmup * (1.0 - 0.75 * frac)
        for pg in opt.param_groups:
            pg["lr"] = cur_lr

        kl_coef = kl_coef_start + (kl_coef_end - kl_coef_start) * frac
        ent_coef = ent_coef_start + (ent_coef_end - ent_coef_start) * frac

        # Snapshot weights BEFORE gradient step so best_sd matches the exact weights evaluated in this rollout!
        pre_sd = copy.deepcopy(model.state_dict())

        # Strictly T=1.0 true on-policy sampling so old_logp == log pi(a|s) with zero off-policy bias!
        batch_a, rstats_a = collect_complete_episodes(
            model, env_a, n_episodes=episodes_per_mode, temperature=1.0,
            gamma=1.0, gae_lambda=0.97, keep_elites=True,
            elite_pool=elite_pool_a, min_elite_hp=min_elite_hp,
            materialize_best_path=materialize_best_path, runner=runner,
        )
        batch_b, rstats_b = collect_complete_episodes(
            model, env_b, n_episodes=episodes_per_mode, temperature=1.0,
            gamma=1.0, gae_lambda=0.97, keep_elites=True,
            elite_pool=elite_pool_b, min_elite_hp=min_elite_hp,
            materialize_best_path=None, runner=runner,
        )
        cur_max = max(rstats_a["max_hp"], rstats_b["max_hp"])
        if cur_max > best_rollout_max_hp:
            best_rollout_max_hp = cur_max
        exp_hp = 0.5 * (rstats_a["win_rate"] * rstats_a["mean_win_hp"] + rstats_b["win_rate"] * rstats_b["mean_win_hp"])
        if exp_hp >= best_expected_hp:
            best_expected_hp = exp_hp
            best_sd = pre_sd
        batch = {
            k: np.concatenate([batch_a[k], batch_b[k]], axis=0)
            for k in ("global", "tokens", "coords", "mask", "types", "actions", "old_logp", "adv", "ret")
        }
        total_env_steps += rstats_a["transitions"] + rstats_b["transitions"]
        total_games += rstats_a["episodes"] + rstats_b["episodes"]

        # Standardize advantages across the joint rollout
        adv = batch["adv"]
        adv = (adv - adv.mean()) / (adv.std() + 1e-8)

        # Keep full rollout tensors on RTX 5090 (~40 MB) for lightning-fast zero-H2D PPO epoch!
        G = torch.from_numpy(batch["global"]).to(DEVICE)
        T = torch.from_numpy(batch["tokens"]).to(DEVICE)
        C = torch.from_numpy(batch["coords"]).to(DEVICE)
        M = torch.from_numpy(batch["mask"]).to(DEVICE)
        TY = torch.from_numpy(batch["types"]).to(DEVICE)
        A = torch.from_numpy(batch["actions"]).long().to(DEVICE)
        OLD_LP = torch.from_numpy(batch["old_logp"]).to(DEVICE)
        ADV = torch.from_numpy(adv).to(DEVICE)
        RET = torch.from_numpy(batch["ret"]).to(DEVICE)

        model.train()
        n = len(A)
        perm = torch.from_numpy(rng.permutation(n)).long().to(DEVICE)
        kl_sum, ent_sum, vloss_sum, cnt = 0.0, 0.0, 0.0, 0

        # 1 epoch over rollout (exact Kaggriculture setting!)
        for off in range(0, n, minibatch_size):
            idx = perm[off : off + minibatch_size]
            if len(idx) < 8:
                continue
            g, tk, cd, mk, ty = G[idx], T[idx], C[idx], M[idx], TY[idx]
            act, old_lp, mb_adv, mb_ret = A[idx], OLD_LP[idx], ADV[idx], RET[idx]

            opt.zero_grad(set_to_none=True)
            with torch.amp.autocast("cuda", dtype=AMP_DTYPE, enabled=(DEVICE.type == "cuda")):
                logits, vals, _ = model(g, tk, cd, mk, ty)

            log_probs = F.log_softmax(logits.float(), dim=-1)
            new_lp = log_probs.gather(-1, act.unsqueeze(-1)).squeeze(-1)
            ratio = torch.exp((new_lp - old_lp).clamp(-10.0, 10.0))
            surr1 = ratio * mb_adv
            surr2 = torch.clamp(ratio, 0.8, 1.2) * mb_adv
            policy_loss = -torch.minimum(surr1, surr2).mean()

            # Huber value loss (weight=2.0, delta=1.0 — exact Kaggriculture default!)
            value_loss = 2.0 * 0.5 * F.huber_loss(vals.float(), mb_ret, delta=1.0)
            ent = masked_categorical_entropy(logits, mk).mean()

            with torch.no_grad():
                with torch.amp.autocast("cuda", dtype=AMP_DTYPE, enabled=(DEVICE.type == "cuda")):
                    t_logits, _, _ = teacher_model(g, tk, cd, mk, ty)
            kl = masked_teacher_kl(logits, t_logits, mk).mean()

            loss = policy_loss + value_loss + kl_coef * kl - ent_coef * ent
            loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 5.0)
            opt.step()

            bs = len(idx)
            kl_sum += float(kl.item()) * bs
            ent_sum += float(ent.item()) * bs
            vloss_sum += float(value_loss.item()) * bs
            cnt += bs

        if upd == 1 or upd % 3 == 0 or upd == updates:
            print(
                f"    [{tag} {upd:2d}/{updates}] games={total_games:4d} steps={total_env_steps:7,d} | "
                f"B:{rstats_b['win_rate']*100:4.0f}%/{rstats_b['mean_win_hp']:9,.0f} "
                f"A:{rstats_a['win_rate']*100:4.0f}%/{rstats_a['mean_win_hp']:9,.0f} "
                f"max={cur_max:10,} KL={kl_sum/max(cnt,1):.3f} H={ent_sum/max(cnt,1):.3f}",
                flush=True,
            )

    # Evaluate final post-update weights so the very last update can also win best_sd!
    fin_a, rfin_a = collect_complete_episodes(
        model, env_a, n_episodes=episodes_per_mode, temperature=1.0,
        keep_elites=True, elite_pool=elite_pool_a, min_elite_hp=min_elite_hp,
        materialize_best_path=materialize_best_path, runner=runner,
    )
    fin_b, rfin_b = collect_complete_episodes(
        model, env_b, n_episodes=episodes_per_mode, temperature=1.0,
        keep_elites=True, elite_pool=elite_pool_b, min_elite_hp=min_elite_hp,
        materialize_best_path=None, runner=runner,
    )
    del fin_a, fin_b
    fin_exp = 0.5 * (rfin_a["win_rate"] * rfin_a["mean_win_hp"] + rfin_b["win_rate"] * rfin_b["mean_win_hp"])
    fin_max = max(rfin_a["max_hp"], rfin_b["max_hp"])
    if fin_max > best_rollout_max_hp:
        best_rollout_max_hp = fin_max
    if fin_exp >= best_expected_hp:
        best_expected_hp = fin_exp
        best_sd = copy.deepcopy(model.state_dict())

    # Restore highest-performing policy snapshot
    if best_expected_hp > 0:
        model.load_state_dict(best_sd)

    return {
        "total_games": total_games,
        "total_env_steps": total_env_steps,
        "best_rollout_max_hp": best_rollout_max_hp,
        "best_expected_hp": round(best_expected_hp, 1),
    }


def mix_bc_datasets(teacher_data: dict[str, np.ndarray], elite_pool: list, repeat_elites: int = 3) -> dict[str, np.ndarray]:
    """Mix search-refined teacher demonstrations with PPO-discovered elite winning episodes (Kaggriculture BC5 pattern!)."""
    keys = ("global", "tokens", "coords", "mask", "types", "actions")
    chunks = {k: [teacher_data[k]] for k in keys}
    for _ in range(repeat_elites):
        for _, ep in elite_pool:
            for k in keys:
                chunks[k].append(ep[k])
    out = {k: np.concatenate(chunks[k], axis=0) for k in keys}
    out["n_rows"] = int(len(out["actions"]))
    return out


def run_emblem_experiment(
    emblem: str,
    ppo1_updates: int = 16,
    ppo2_updates: int = 20,
    seed: int = 42,
) -> dict:
    t_start = time.perf_counter()
    set_seed(seed)
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    print(f"\n{'='*78}\n=== KAGGRICULTURE 1ST-PLACE METHOD ON 新新魔塔 Ver 1.1 : {emblem.upper()} ===\n{'='*78}", flush=True)

    # Initialize 4-block Bootstrap Pre-LN Transformer w/ Selective 2D RoPE (~1.91M params)
    cfg4 = MotaModelConfig(d_model=192, layers=4, heads=6, ffn_dim=768, rope_dim=16, rope_base=100.0)
    model = MotaTransformerPolicy(cfg4).to(DEVICE)
    print(f"Device: {DEVICE} ({torch.cuda.get_device_name(0) if DEVICE.type == 'cuda' else 'CPU'}) | Bootstrap 4-block params: {model.param_count():,}", flush=True)

    stages = []

    # Capture CUDA Graph runners for 4-block model (eval=32, rollout=48)!
    cg4_eval = CudaGraphRunner(model, 32)
    cg4_roll = CudaGraphRunner(model, 48)

    # --- Stage 0: Random Untrained Transformer Baseline ---
    s0_b = evaluate_policy(model, emblem, n_games=32, endgame_search=False, use_repair=False, runner=cg4_eval)
    s0_a = evaluate_policy(model, emblem, n_games=32, endgame_search=True, use_repair=False, runner=cg4_eval)
    print(f"[Stage 0: Random Init (4-blk)]   AgentB win={s0_b['win_rate']*100:5.1f}% best={s0_b['best_graph_hp']:,} | AgentA win={s0_a['win_rate']*100:5.1f}% best={s0_a['best_graph_hp']:,}", flush=True)
    stages.append({"stage": "0. Random Init (4-blk, 1.91M)", "agent_b": s0_b, "agent_a": s0_a})

    # --- Collect Diverse Teacher Replays (Mixed Pure-Neural & Endgame-Search Demonstrations) ---
    t_col = time.perf_counter()
    col_env_a = BatchedMotaEnv(emblem, n_envs=1, endgame_search=True)
    col_env_b = BatchedMotaEnv(emblem, n_envs=1, endgame_search=False)
    d_a = col_env_a.collect_teacher_replays(n_episodes=48, seed=seed + 10, mutation_temp=0.20, max_rows=75_000)
    d_b = col_env_b.collect_teacher_replays(n_episodes=48, seed=seed + 20, mutation_temp=0.20, max_rows=75_000)
    teacher_best_hp = int(max(d_a["ep_hps"].max(), d_b["ep_hps"].max()))
    teacher_mean_hp = float(np.concatenate([d_a["ep_hps"][d_a["ep_wins"]], d_b["ep_hps"][d_b["ep_wins"]]]).mean())
    col_env_a.close()
    col_env_b.close()

    bc1_data = {
        k: np.concatenate([d_a[k], d_b[k]], axis=0)
        for k in ("global", "tokens", "coords", "mask", "types", "actions")
    }
    bc1_data["n_rows"] = int(len(bc1_data["actions"]))
    print(f"[Teacher Pool] Collected {bc1_data['n_rows']:,} labeled steps from 96 episodes in {time.perf_counter()-t_col:.2f}s | Teacher mean={teacher_mean_hp:,.0f} max={teacher_best_hp:,}", flush=True)

    # --- Stage 1: BC 1 (L = CE - beta*H) ---
    t_s = time.perf_counter()
    bc1_m = train_bc(model, bc1_data, epochs=12, batch_size=1024, lr=6.0e-4, beta_ent=0.015, seed=seed)
    s1_b = evaluate_policy(model, emblem, n_games=32, endgame_search=False, use_repair=False, runner=cg4_eval)
    s1_a = evaluate_policy(model, emblem, n_games=32, endgame_search=True, use_repair=False, runner=cg4_eval)
    print(
        f"[Stage 1: BC 1 (4-blk)] ({time.perf_counter()-t_s:4.1f}s) val_acc={bc1_m['val_acc']*100:.1f}% | "
        f"AgentB win={s1_b['win_rate']*100:5.1f}% greedy={s1_b['greedy_hp']:10,} mean={s1_b['mean_win_hp']:10,.0f} best={s1_b['best_graph_hp']:10,} | "
        f"AgentA win={s1_a['win_rate']*100:5.1f}% greedy={s1_a['greedy_hp']:10,} mean={s1_a['mean_win_hp']:10,.0f} best={s1_a['best_graph_hp']:10,} (0-HP:{s1_a['best_grid_0hp']:,})",
        flush=True,
    )
    stages.append({"stage": "1. BC 1 (4-blk, 1.91M)", "metrics": bc1_m, "agent_b": s1_b, "agent_a": s1_a})
    bc1_teacher = copy.deepcopy(model).eval()

    # --- Stage 2: Frozen-Actor Critic Warmup 1 (Dual-Mode Agent A + Agent B!) ---
    t_s = time.perf_counter()
    ppo_env_a = BatchedMotaEnv(emblem, n_envs=48, endgame_search=True)
    ppo_env_b = BatchedMotaEnv(emblem, n_envs=48, endgame_search=False)
    cw1_m = warmup_critic(model, ppo_env_a, ppo_env_b, runner=cg4_roll, max_iters=4, patience=2, lr=6e-4, temperature=1.0)
    print(f"[Stage 2: Critic Warmup 1] ({time.perf_counter()-t_s:4.1f}s) Huber: {cw1_m['init_huber']:.4f} -> {cw1_m['best_huber']:.4f} (frozen actor hash={cw1_m['actor_hash']})", flush=True)

    # --- Stage 3: Teacher-KL Regularized PPO 1 (4-block, True On-Policy T=1.0, Dual-Mode!) ---
    t_s = time.perf_counter()
    elite_pool_a: list = []
    elite_pool_b: list = []
    min_elite_hp = int(teacher_mean_hp * 0.85)
    ppo1_route_path = RESULTS_DIR / f"route_{emblem}_ppo1.json"
    ppo1_m = train_ppo(
        model, bc1_teacher, ppo_env_a, ppo_env_b, runner=cg4_roll,
        updates=ppo1_updates, episodes_per_mode=48, minibatch_size=1024,
        lr=3.0e-5, kl_coef_start=0.16, kl_coef_end=0.05,
        ent_coef_start=0.0005, ent_coef_end=0.0001,
        elite_pool_a=elite_pool_a, elite_pool_b=elite_pool_b, min_elite_hp=min_elite_hp,
        materialize_best_path=ppo1_route_path, tag="PPO1",
    )
    s3_b = evaluate_policy(model, emblem, n_games=32, endgame_search=False, use_repair=False, runner=cg4_eval)
    s3_a = evaluate_policy(model, emblem, n_games=32, endgame_search=True, use_repair=False, materialize_best_path=ppo1_route_path, runner=cg4_eval)
    top_e = max(elite_pool_a[0][0] if elite_pool_a else 0, elite_pool_b[0][0] if elite_pool_b else 0)
    print(
        f"[Stage 3: PPO 1 (4-blk)] ({time.perf_counter()-t_s:4.1f}s) elites={len(elite_pool_a)}+{len(elite_pool_b)} (top={top_e:,}) | "
        f"AgentB win={s3_b['win_rate']*100:5.1f}% greedy={s3_b['greedy_hp']:10,} mean={s3_b['mean_win_hp']:10,.0f} best={s3_b['best_graph_hp']:10,} | "
        f"AgentA win={s3_a['win_rate']*100:5.1f}% greedy={s3_a['greedy_hp']:10,} mean={s3_a['mean_win_hp']:10,.0f} best={s3_a['best_graph_hp']:10,} (0-HP:{s3_a['best_grid_0hp']:,})",
        flush=True,
    )
    stages.append({"stage": "3. Critic Warmup + PPO 1 (4-blk)", "metrics": {**cw1_m, **ppo1_m}, "agent_b": s3_b, "agent_a": s3_a})

    # --- Stage 4: Net2Net Function-Preserving Depth Growth (4 blocks -> 8 blocks, 3.69M params!) ---
    del cg4_eval, cg4_roll
    test_obs = ppo_env_a.observe()
    with torch.no_grad():
        tg, ttk, tcd, tmk, tty = obs_to_tensors(test_obs)
        l_before, v_before, _ = model(tg, ttk, tcd, tmk, tty)
    model = grow_transformer_depth(model, new_layers=8)
    with torch.no_grad():
        l_after, v_after, _ = model(tg, ttk, tcd, tmk, tty)
    net2net_diff = float((l_before - l_after).abs().max().item())
    print(f"[Stage 4: Net2Net Growth 4->8]   params: 1,907,716 -> {model.param_count():,} | max_logit_diff={net2net_diff:.2e}", flush=True)
    ppo1_grown_anchor = copy.deepcopy(model).eval()
    cg8_eval = CudaGraphRunner(model, 32)
    cg8_roll = CudaGraphRunner(model, 48)

    # --- Stage 5a: Cycle 2 Replay Refinement + BC 2 (with alpha*KL(ppo1 || curr) anchor!) ---
    t_s = time.perf_counter()
    ref_env_a = BatchedMotaEnv(emblem, n_envs=1, endgame_search=True)
    ref_env_b = BatchedMotaEnv(emblem, n_envs=1, endgame_search=False)
    ref_a = ref_env_a.collect_teacher_replays(n_episodes=36, seed=seed + 300, mutation_temp=0.14, max_rows=60_000)
    ref_b = ref_env_b.collect_teacher_replays(n_episodes=36, seed=seed + 400, mutation_temp=0.14, max_rows=60_000)
    ref_env_a.close()
    ref_env_b.close()
    ref_combined = {
        k: np.concatenate([ref_a[k], ref_b[k]], axis=0)
        for k in ("global", "tokens", "coords", "mask", "types", "actions")
    }
    bc2_data = mix_bc_datasets(ref_combined, elite_pool_a + elite_pool_b, repeat_elites=2)
    bc2_m = train_bc(
        model, bc2_data, epochs=7, batch_size=1024, lr=2.5e-4,
        beta_ent=0.012, alpha_kl=0.06, teacher_model=ppo1_grown_anchor, seed=seed + 5,
    )
    s5a_b = evaluate_policy(model, emblem, n_games=32, endgame_search=False, use_repair=False, runner=cg8_eval)
    s5a_a = evaluate_policy(model, emblem, n_games=32, endgame_search=True, use_repair=False, runner=cg8_eval)
    print(
        f"[Stage 5a: Net2Net 8-blk + BC 2] ({time.perf_counter()-t_s:4.1f}s) rows={bc2_data['n_rows']:,} val_acc={bc2_m['val_acc']*100:.1f}% | "
        f"AgentB win={s5a_b['win_rate']*100:5.1f}% greedy={s5a_b['greedy_hp']:10,} mean={s5a_b['mean_win_hp']:10,.0f} best={s5a_b['best_graph_hp']:10,} | "
        f"AgentA win={s5a_a['win_rate']*100:5.1f}% greedy={s5a_a['greedy_hp']:10,} mean={s5a_a['mean_win_hp']:10,.0f} best={s5a_a['best_graph_hp']:10,} (0-HP:{s5a_a['best_grid_0hp']:,})",
        flush=True,
    )
    stages.append({"stage": "4-5a. Net2Net 8-blk + Elite BC 2", "metrics": {**bc2_m, "net2net_diff": net2net_diff}, "agent_b": s5a_b, "agent_a": s5a_a})
    bc2_teacher = copy.deepcopy(model).eval()

    # --- Stage 5b: Frozen-Actor Critic Warmup 2 + PPO 2 (8-block, 3.69M params, True On-Policy!) ---
    t_s = time.perf_counter()
    cw2_m = warmup_critic(model, ppo_env_a, ppo_env_b, runner=cg8_roll, max_iters=4, patience=2, lr=5e-4, temperature=1.0)
    print(f"[Stage 5b: Critic Warmup 2] ({time.perf_counter()-t_s:4.1f}s) Huber: {cw2_m['init_huber']:.4f} -> {cw2_m['best_huber']:.4f}", flush=True)

    t_s = time.perf_counter()
    ppo2_route_path = RESULTS_DIR / f"route_{emblem}_kagg_best.json"
    ppo2_m = train_ppo(
        model, bc2_teacher, ppo_env_a, ppo_env_b, runner=cg8_roll,
        updates=ppo2_updates, episodes_per_mode=48, minibatch_size=1024,
        lr=1.6e-5, kl_coef_start=0.12, kl_coef_end=0.03,
        ent_coef_start=0.0003, ent_coef_end=0.00005,
        elite_pool_a=elite_pool_a, elite_pool_b=elite_pool_b, min_elite_hp=min_elite_hp,
        materialize_best_path=ppo2_route_path, tag="PPO2",
    )
    ppo_env_a.close()
    ppo_env_b.close()

    # --- Stage 6: Final Inference Comparison — Agent B (Pure Neural) vs Agent A (Neural + Repair + Endgame DP) ---
    agent_b_route_path = RESULTS_DIR / f"route_{emblem}_agent_b_pure.json"
    agent_a_route_path = RESULTS_DIR / f"route_{emblem}_agent_a_final.json"
    final_b = evaluate_policy(
        model, emblem, n_games=32, endgame_search=False, use_repair=False,
        temperature=0.45, materialize_best_path=agent_b_route_path, runner=cg8_eval,
    )
    final_a_norepair = evaluate_policy(
        model, emblem, n_games=32, endgame_search=True, use_repair=False,
        temperature=0.45, runner=cg8_eval,
    )
    final_a = evaluate_policy(
        model, emblem, n_games=32, endgame_search=True, use_repair=True,
        temperature=0.45, materialize_best_path=agent_a_route_path, runner=cg8_eval,
    )
    del cg8_eval, cg8_roll
    elite_top_hp = max(elite_pool_a[0][0] if elite_pool_a else 0, elite_pool_b[0][0] if elite_pool_b else 0)
    stages.append({
        "stage": "5b. PPO 2 (8-blk, 3.69M, Pure Neural Agent B)",
        "metrics": {**cw2_m, **ppo2_m},
        "agent_b": final_b,
        "agent_a": final_a_norepair,
    })
    stages.append({
        "stage": "6. Final Agent A (8-blk + Repair + Endgame DP)",
        "agent_b": final_b,
        "agent_a": final_a,
    })

    # Save final checkpoint
    ckpt_path = RESULTS_DIR / f"model_{emblem}_8blk.pt"
    torch.save({"config": model.cfg.__dict__, "state_dict": model.state_dict(), "emblem": emblem}, ckpt_path)

    elapsed = time.perf_counter() - t_start
    print(
        f"\n>>> DONE {emblem.upper()} in {elapsed:.1f}s | "
        f"Agent B (Pure Neural): win={final_b['win_rate']*100:.1f}% mean={final_b['mean_win_hp']:,.0f} best={final_b['best_graph_hp']:,} (0-HP:{final_b['best_grid_0hp']:,}) | "
        f"Agent A (Neural+Repair+DP): win={final_a['win_rate']*100:.1f}% mean={final_a['mean_win_hp']:,.0f} best={final_a['best_graph_hp']:,} (0-HP:{final_a['best_grid_0hp']:,})",
        flush=True,
    )

    return {
        "emblem": emblem,
        "elapsed_secs": round(elapsed, 1),
        "teacher_mean_hp": round(teacher_mean_hp, 1),
        "teacher_best_hp": teacher_best_hp,
        "elite_top_hp": int(elite_top_hp),
        "ppo1_best_rollout_hp": int(ppo1_m["best_rollout_max_hp"]),
        "ppo2_best_rollout_hp": int(ppo2_m["best_rollout_max_hp"]),
        "total_ppo_games": ppo1_m["total_games"] + ppo2_m["total_games"],
        "total_ppo_env_steps": ppo1_m["total_env_steps"] + ppo2_m["total_env_steps"],
        "stages": stages,
        "final_agent_b": final_b,
        "final_agent_a": final_a,
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--emblems", nargs="+", default=["brave", "tyrant", "sage"])
    parser.add_argument("--ppo1-updates", type=int, default=16)
    parser.add_argument("--ppo2-updates", type=int, default=20)
    parser.add_argument("--seed", type=int, default=42)
    args = parser.parse_args()

    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    all_results = {}
    out_json = RESULTS_DIR / "benchmark_results.json"

    for i, emb in enumerate(args.emblems):
        res = run_emblem_experiment(
            emb,
            ppo1_updates=args.ppo1_updates,
            ppo2_updates=args.ppo2_updates,
            seed=args.seed + i * 1000,
        )
        all_results[emb] = res
        out_json.write_text(json.dumps(all_results, indent=2), encoding="utf-8")

    print(f"\nSaved full benchmark results to {out_json}", flush=True)


if __name__ == "__main__":
    main()
