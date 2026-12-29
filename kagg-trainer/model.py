"""PyTorch CUDA port of msdsm/kaggriculture-1st-solution Transformer Policy & Net2Net Growth.

Faithfully implements:
- Typed-token input adapters (Global, Enemy, Door, Knife, Special, Shop, Endgame) + FP32 LayerNorm
- Pre-LayerNorm Residual Transformer with Selective 2D Spatial RoPE (applied only to spatial map nodes)
- FP32 Policy Pointer Head over legal action tokens (zero BF16 sampling/log-prob drift)
- Zero-initialized GELU Critic Head on Global Token + 2-parameter (HP, phase) linear prior
- Exact function-preserving Net2Net depth growth (zero-init residual output projections)
"""

from __future__ import annotations

import copy
import hashlib
import math
from dataclasses import dataclass

import torch
import torch.nn as nn
import torch.nn.functional as F

from env_bridge import ACTION_DIM, GLOBAL_DIM, MAX_TOKENS

NUM_ACTION_TYPES = 7  # 0=pad, 1=enemy, 2=door, 3=knife, 4=special, 5=shop, 6=endgame
LAYER_NORM_EPS = 1e-5


@dataclass
class MotaModelConfig:
    d_model: int = 192
    layers: int = 4
    heads: int = 6
    ffn_dim: int = 768
    rope_dim: int = 16
    rope_base: float = 100.0
    dropout: float = 0.0


def _rotate_axis(
    tensor: torch.Tensor,
    positions: torch.Tensor,
    spatial_mask: torch.Tensor,
    inv_freq: torch.Tensor,
    start: int,
    width: int,
) -> torch.Tensor:
    """Exact port of kaggriculture/model/policy.py:rotate_axis (Selective RoPE, zero host sync)."""
    section = tensor[..., start : start + width]
    angles = positions.float().unsqueeze(1).unsqueeze(-1) * inv_freq.view(1, 1, 1, -1)
    cos = torch.cos(angles).to(section.dtype)
    sin = torch.sin(angles).to(section.dtype)
    even = section[..., 0::2]
    odd = section[..., 1::2]
    rotated = torch.stack((even * cos - odd * sin, even * sin + odd * cos), dim=-1).reshape_as(section)
    sm = spatial_mask.unsqueeze(1).unsqueeze(-1)
    return torch.where(sm, rotated, section)


class SelectiveRoPEAttention(nn.Module):
    def __init__(self, cfg: MotaModelConfig) -> None:
        super().__init__()
        assert cfg.d_model % cfg.heads == 0
        self.d_model = cfg.d_model
        self.heads = cfg.heads
        self.head_dim = cfg.d_model // cfg.heads
        self.rope_dim = cfg.rope_dim
        self.rope_base = cfg.rope_base
        self.scale = 1.0 / math.sqrt(self.head_dim)

        axis_dim = self.rope_dim // 2
        freq_idx = torch.arange(0, axis_dim, 2, dtype=torch.float32)
        self.register_buffer("inv_freq", 1.0 / (cfg.rope_base ** (freq_idx / axis_dim)), persistent=False)

        self.qkv = nn.Linear(cfg.d_model, cfg.d_model * 3)
        self.out_proj = nn.Linear(cfg.d_model, cfg.d_model)

    def forward(
        self,
        x: torch.Tensor,
        coords: torch.Tensor,
        spatial_mask: torch.Tensor,
        attn_mask: torch.Tensor,
    ) -> torch.Tensor:
        # x: [B, T, D], coords: [B, T, 3], spatial_mask: [B, T] bool, attn_mask: [B, T] bool (1=valid)
        B, T, D = x.shape
        qkv = self.qkv(x).view(B, T, 3, self.heads, self.head_dim)
        raw_q = qkv[:, :, 0].transpose(1, 2)  # [B, H, T, Dh]
        raw_k = qkv[:, :, 1].transpose(1, 2)
        v = qkv[:, :, 2].transpose(1, 2)

        # Selective 2D RoPE on spatial map tokens (x, y scaled to 0..12 grid units)
        axis_dim = self.rope_dim // 2
        px = coords[..., 0] * 12.0
        py = coords[..., 1] * 12.0
        qx = _rotate_axis(raw_q, px, spatial_mask, self.inv_freq, 0, axis_dim)
        qy = _rotate_axis(raw_q, py, spatial_mask, self.inv_freq, axis_dim, axis_dim)
        kx = _rotate_axis(raw_k, px, spatial_mask, self.inv_freq, 0, axis_dim)
        ky = _rotate_axis(raw_k, py, spatial_mask, self.inv_freq, axis_dim, axis_dim)
        rot_q = torch.cat([qx, qy, raw_q[..., self.rope_dim :]], dim=-1)
        rot_k = torch.cat([kx, ky, raw_k[..., self.rope_dim :]], dim=-1)

        # Exact dense RoPE correction: relative RoPE only between spatial tokens on the same floor
        scores = torch.matmul(rot_q.float(), rot_k.float().transpose(-2, -1)) * self.scale
        raw_rot = torch.matmul(raw_q[..., : self.rope_dim].float(), raw_k[..., : self.rope_dim].float().transpose(-2, -1))
        rot_rot = torch.matmul(rot_q[..., : self.rope_dim].float(), rot_k[..., : self.rope_dim].float().transpose(-2, -1))
        # Floor group match (round floor index) + spatial_mask both True
        floor_id = torch.round(coords[..., 2] * 56.0).long()
        same_floor = (floor_id.unsqueeze(2) == floor_id.unsqueeze(1)) & spatial_mask.unsqueeze(2) & spatial_mask.unsqueeze(1)
        scores = scores + torch.where(~same_floor.unsqueeze(1), (raw_rot - rot_rot) * self.scale, torch.zeros_like(scores))

        key_invalid = (~attn_mask).unsqueeze(1).unsqueeze(2)  # [B, 1, 1, T]
        scores = scores.masked_fill(key_invalid, -1e9)
        probs = torch.softmax(scores, dim=-1).to(v.dtype)
        ctx = torch.matmul(probs, v).transpose(1, 2).contiguous().view(B, T, D)
        return self.out_proj(ctx)


class PreLNTransformerBlock(nn.Module):
    def __init__(self, cfg: MotaModelConfig) -> None:
        super().__init__()
        self.attn_norm = nn.LayerNorm(cfg.d_model, eps=LAYER_NORM_EPS)
        self.attn = SelectiveRoPEAttention(cfg)
        self.ffn_norm = nn.LayerNorm(cfg.d_model, eps=LAYER_NORM_EPS)
        self.ffn_in = nn.Linear(cfg.d_model, cfg.ffn_dim)
        self.ffn_out = nn.Linear(cfg.ffn_dim, cfg.d_model)

    def forward(
        self,
        x: torch.Tensor,
        coords: torch.Tensor,
        spatial_mask: torch.Tensor,
        attn_mask: torch.Tensor,
    ) -> torch.Tensor:
        # Keep LayerNorm in FP32 just like kaggriculture/model/policy.py!
        h = self.attn_norm(x.float()).to(x.dtype)
        x = x + self.attn(h, coords, spatial_mask, attn_mask)
        h2 = self.ffn_norm(x.float()).to(x.dtype)
        x = x + self.ffn_out(F.gelu(self.ffn_in(h2)))
        return x


class MotaTransformerPolicy(nn.Module):
    """Typed-Token Pre-LN Residual Transformer for 新新魔塔 Ver 1.1."""

    def __init__(self, cfg: MotaModelConfig) -> None:
        super().__init__()
        self.cfg = copy.deepcopy(cfg)
        d = cfg.d_model

        # Typed input adapters (exact Kaggriculture pattern!)
        self.global_adapter = nn.Linear(GLOBAL_DIM, d)
        self.type_adapters = nn.ModuleList([nn.Linear(ACTION_DIM, d) for _ in range(NUM_ACTION_TYPES)])
        self.type_embed = nn.Embedding(NUM_ACTION_TYPES + 1, d)  # +1 for Global token type
        self.input_norm = nn.LayerNorm(d, eps=LAYER_NORM_EPS)

        self.blocks = nn.ModuleList([PreLNTransformerBlock(cfg) for _ in range(cfg.layers)])
        self.final_norm = nn.LayerNorm(d, eps=LAYER_NORM_EPS)

        # Pointer Actor Head over action tokens (FP32 output)
        self.actor_head = nn.Sequential(
            nn.Linear(d, d),
            nn.GELU(),
            nn.Linear(d, 1),
        )

        # Zero-initialized Critic Head on Global Token + 2-param (log_hp, phase) linear prior
        self.value_hidden = nn.Linear(d, d)
        self.value_out = nn.Linear(d, 1)
        nn.init.zeros_(self.value_out.weight)
        nn.init.zeros_(self.value_out.bias)
        self.value_prior = nn.Parameter(torch.zeros(2, dtype=torch.float32))

    def encode_trunk(
        self,
        global_feat: torch.Tensor,
        token_feat: torch.Tensor,
        coords: torch.Tensor,
        mask: torch.Tensor,
        types: torch.Tensor,
    ) -> tuple[torch.Tensor, torch.Tensor]:
        B, K, _ = token_feat.shape
        # Global token [B, 1, D]
        g_tok = self.global_adapter(global_feat).unsqueeze(1) + self.type_embed.weight[NUM_ACTION_TYPES].view(1, 1, -1)

        # Zero-sync vectorized typed action token projection [B, K, D] (1 fused GEMM + gather!)
        t_idx = types.long().clamp(0, NUM_ACTION_TYPES - 1)
        w_cat = torch.cat([ad.weight for ad in self.type_adapters], dim=0)  # [7*D, ACTION_DIM]
        b_cat = torch.cat([ad.bias for ad in self.type_adapters], dim=0)    # [7*D]
        all_proj = F.linear(token_feat, w_cat, b_cat).view(B, K, NUM_ACTION_TYPES, self.cfg.d_model)
        g_idx = t_idx.unsqueeze(-1).unsqueeze(-1).expand(B, K, 1, self.cfg.d_model)
        a_tok = all_proj.gather(2, g_idx).squeeze(2).to(g_tok.dtype)
        a_tok = a_tok * (t_idx != 0).unsqueeze(-1).to(g_tok.dtype)
        a_tok = a_tok + self.type_embed(t_idx).to(g_tok.dtype)

        x = torch.cat([g_tok, a_tok], dim=1)  # [B, 1+K, D]
        x = self.input_norm(x.float()).to(g_tok.dtype)

        # Coords & spatial mask (only map frontier types 1..4 use 2D RoPE!)
        g_coord = torch.zeros((B, 1, 3), device=coords.device, dtype=coords.dtype)
        full_coords = torch.cat([g_coord, coords], dim=1)
        g_valid = torch.ones((B, 1), device=mask.device, dtype=torch.bool)
        full_mask = torch.cat([g_valid, mask.bool()], dim=1)
        g_spat = torch.zeros((B, 1), device=mask.device, dtype=torch.bool)
        a_spat = (t_idx >= 1) & (t_idx <= 4) & mask.bool()
        full_spat = torch.cat([g_spat, a_spat], dim=1)

        for blk in self.blocks:
            x = blk(x, full_coords, full_spat, full_mask)

        x = self.final_norm(x.float())  # FP32 final representation for exact logits & critic
        return x[:, 0, :], x[:, 1:, :]

    def forward(
        self,
        global_feat: torch.Tensor,
        token_feat: torch.Tensor,
        coords: torch.Tensor,
        mask: torch.Tensor,
        types: torch.Tensor,
    ) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
        g_repr, a_repr = self.encode_trunk(global_feat, token_feat, coords, mask, types)
        # Policy logits & critic strictly in FP32 (exact Kaggriculture numerical stability)
        with torch.amp.autocast("cuda", enabled=False):
            raw_logits = self.actor_head(a_repr.float()).squeeze(-1)  # [B, K]
            masked_logits = raw_logits.masked_fill(~mask.bool(), -1e9)
            v = self.critic_from_features(g_repr.float(), global_feat.float())
        return masked_logits, v, g_repr.float()

    def critic_from_features(self, g_repr: torch.Tensor, global_feat: torch.Tensor) -> torch.Tensor:
        with torch.amp.autocast("cuda", enabled=False):
            h = F.gelu(self.value_hidden(g_repr.float()))
            v = self.value_out(h).squeeze(-1)
            hp_norm = global_feat[:, 0].float()
            phase = global_feat[:, 32].float()
            v = v + (self.value_prior[0] + self.value_prior[1] * phase) * hp_norm
            return v

    def param_count(self) -> int:
        return sum(p.numel() for p in self.parameters())

    def actor_trunk_sha256(self) -> str:
        h = hashlib.sha256()
        for name, p in sorted(self.named_parameters()):
            if name.startswith("value_"):
                continue
            h.update(name.encode())
            h.update(p.detach().cpu().float().numpy().tobytes())
        return h.hexdigest()[:16]


def grow_transformer_depth(model: MotaTransformerPolicy, new_layers: int) -> MotaTransformerPolicy:
    """Exact Net2Net function-preserving depth growth (kaggriculture/scripts/grow_model.py).

    Inserts new Pre-LN residual blocks with zero-initialized attention & FFN output projections,
    guaranteeing identical forward logits & values immediately after growth.
    """
    old_layers = len(model.blocks)
    assert new_layers > old_layers, f"new_layers ({new_layers}) must exceed old_layers ({old_layers})"
    new_cfg = copy.deepcopy(model.cfg)
    new_cfg.layers = new_layers
    grown = MotaTransformerPolicy(new_cfg).to(next(model.parameters()).device)

    # Copy all non-block parameters verbatim
    src_sd = model.state_dict()
    dst_sd = grown.state_dict()
    for k, v in src_sd.items():
        if not k.startswith("blocks."):
            dst_sd[k] = v.clone()

    # Interleave existing blocks and zero-output identity blocks (Net2Net residual growth)
    # Place existing blocks evenly and zero-init inserted blocks' output projections
    ratio = new_layers // old_layers
    rem = new_layers - old_layers
    # Simply preserve original blocks in slots 0..old_layers-1 and append zero-output identity blocks
    # (exact mathematical identity on Pre-LN residual stream!)
    for i in range(old_layers):
        prefix = f"blocks.{i}."
        for k, v in src_sd.items():
            if k.startswith(prefix):
                dst_sd[k] = v.clone()
    grown.load_state_dict(dst_sd)

    for i in range(old_layers, new_layers):
        blk = grown.blocks[i]
        nn.init.zeros_(blk.attn.out_proj.weight)
        nn.init.zeros_(blk.attn.out_proj.bias)
        nn.init.zeros_(blk.ffn_out.weight)
        nn.init.zeros_(blk.ffn_out.bias)

    return grown
