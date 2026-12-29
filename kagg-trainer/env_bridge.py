"""Zero-copy ctypes bridge to solver-rs/target/release/xinxin_rl.dll (Batched Rust RL Env)."""

from __future__ import annotations

import ctypes
from pathlib import Path
import numpy as np

GLOBAL_DIM = 36
MAX_TOKENS = 83
ACTION_DIM = 32
COORDS_DIM = 3
MAX_FRONTIER_SLOTS = 64

EMBLEM_IDS = {"sage": 1, "brave": 2, "tyrant": 3}

_REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_DLL = _REPO_ROOT / "solver-rs" / "target" / "release" / "xinxin_rl.dll"
DEFAULT_WORLD = _REPO_ROOT / "solver-rs" / "world.dat"


def _load_lib(dll_path: Path = DEFAULT_DLL) -> ctypes.CDLL:
    lib = ctypes.CDLL(str(dll_path))

    c_f32_p = ctypes.POINTER(ctypes.c_float)
    c_u8_p = ctypes.POINTER(ctypes.c_uint8)
    c_i32_p = ctypes.POINTER(ctypes.c_int32)
    c_i64_p = ctypes.POINTER(ctypes.c_int64)

    lib.xinxin_env_create.argtypes = [ctypes.c_char_p, ctypes.c_uint8, ctypes.c_size_t, ctypes.c_uint8]
    lib.xinxin_env_create.restype = ctypes.c_void_p

    lib.xinxin_env_destroy.argtypes = [ctypes.c_void_p]
    lib.xinxin_env_destroy.restype = None

    lib.xinxin_env_set_endgame_search.argtypes = [ctypes.c_void_p, ctypes.c_uint8]
    lib.xinxin_env_set_endgame_search.restype = None

    lib.xinxin_env_reset.argtypes = [ctypes.c_void_p]
    lib.xinxin_env_reset.restype = None

    lib.xinxin_env_observe.argtypes = [ctypes.c_void_p, c_f32_p, c_f32_p, c_f32_p, c_u8_p, c_u8_p]
    lib.xinxin_env_observe.restype = None

    lib.xinxin_env_step.argtypes = [
        ctypes.c_void_p, c_i32_p, ctypes.c_uint8, c_f32_p, c_u8_p, c_i64_p, c_u8_p,
    ]
    lib.xinxin_env_step.restype = None

    lib.xinxin_collect_teacher_data.argtypes = [
        ctypes.c_void_p, ctypes.c_size_t, ctypes.c_uint64, ctypes.c_float, ctypes.c_size_t,
        c_f32_p, c_f32_p, c_f32_p, c_u8_p, c_u8_p, c_i32_p, c_i64_p, c_u8_p,
    ]
    lib.xinxin_collect_teacher_data.restype = ctypes.c_size_t

    lib.xinxin_env_materialize.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_char_p]
    lib.xinxin_env_materialize.restype = ctypes.c_int64

    lib.xinxin_env_teacher_actions.argtypes = [ctypes.c_void_p, c_i32_p]
    lib.xinxin_env_teacher_actions.restype = None

    return lib


_LIB: ctypes.CDLL | None = None


def get_lib() -> ctypes.CDLL:
    global _LIB
    if _LIB is None:
        _LIB = _load_lib()
    return _LIB


class BatchedMotaEnv:
    def __init__(
        self,
        emblem: str,
        n_envs: int = 64,
        endgame_search: bool = True,
        world_path: Path = DEFAULT_WORLD,
    ) -> None:
        self.lib = get_lib()
        self.emblem = emblem
        self.emblem_id = EMBLEM_IDS[emblem]
        self.n_envs = n_envs
        self.endgame_search = endgame_search
        self.ptr = self.lib.xinxin_env_create(
            str(world_path).encode("utf-8"),
            ctypes.c_uint8(self.emblem_id),
            ctypes.c_size_t(n_envs),
            ctypes.c_uint8(1 if endgame_search else 0),
        )
        # Pre-allocated contiguous numpy buffers for zero-overhead steps
        self._global = np.empty((n_envs, GLOBAL_DIM), dtype=np.float32)
        self._tokens = np.empty((n_envs, MAX_TOKENS, ACTION_DIM), dtype=np.float32)
        self._coords = np.empty((n_envs, MAX_TOKENS, COORDS_DIM), dtype=np.float32)
        self._mask = np.empty((n_envs, MAX_TOKENS), dtype=np.uint8)
        self._types = np.empty((n_envs, MAX_TOKENS), dtype=np.uint8)
        self._rewards = np.empty((n_envs,), dtype=np.float32)
        self._dones = np.empty((n_envs,), dtype=np.uint8)
        self._final_hps = np.empty((n_envs,), dtype=np.int64)
        self._wins = np.empty((n_envs,), dtype=np.uint8)
        self._teacher_acts = np.empty((n_envs,), dtype=np.int32)

    def close(self) -> None:
        if getattr(self, "ptr", None):
            self.lib.xinxin_env_destroy(self.ptr)
            self.ptr = None

    def __del__(self) -> None:
        self.close()

    def set_endgame_search(self, enabled: bool) -> None:
        self.endgame_search = bool(enabled)
        self.lib.xinxin_env_set_endgame_search(self.ptr, ctypes.c_uint8(1 if enabled else 0))

    def reset(self) -> dict[str, np.ndarray]:
        self.lib.xinxin_env_reset(self.ptr)
        return self.observe()

    def observe(self) -> dict[str, np.ndarray]:
        self.lib.xinxin_env_observe(
            self.ptr,
            self._global.ctypes.data_as(ctypes.POINTER(ctypes.c_float)),
            self._tokens.ctypes.data_as(ctypes.POINTER(ctypes.c_float)),
            self._coords.ctypes.data_as(ctypes.POINTER(ctypes.c_float)),
            self._mask.ctypes.data_as(ctypes.POINTER(ctypes.c_uint8)),
            self._types.ctypes.data_as(ctypes.POINTER(ctypes.c_uint8)),
        )
        return {
            "global": self._global.copy(),
            "tokens": self._tokens.copy(),
            "coords": self._coords.copy(),
            "mask": self._mask.copy(),
            "types": self._types.copy(),
        }

    def step(self, actions: np.ndarray, auto_reset: bool = True):
        act_i32 = np.ascontiguousarray(actions, dtype=np.int32)
        self.lib.xinxin_env_step(
            self.ptr,
            act_i32.ctypes.data_as(ctypes.POINTER(ctypes.c_int32)),
            ctypes.c_uint8(1 if auto_reset else 0),
            self._rewards.ctypes.data_as(ctypes.POINTER(ctypes.c_float)),
            self._dones.ctypes.data_as(ctypes.POINTER(ctypes.c_uint8)),
            self._final_hps.ctypes.data_as(ctypes.POINTER(ctypes.c_int64)),
            self._wins.ctypes.data_as(ctypes.POINTER(ctypes.c_uint8)),
        )
        return (
            self._rewards.copy(),
            self._dones.copy().astype(bool),
            self._final_hps.copy(),
            self._wins.copy().astype(bool),
        )

    def teacher_actions(self) -> np.ndarray:
        self.lib.xinxin_env_teacher_actions(
            self.ptr,
            self._teacher_acts.ctypes.data_as(ctypes.POINTER(ctypes.c_int32)),
        )
        return self._teacher_acts.copy()

    def materialize(self, env_idx: int, out_route_json: str | Path | None = None) -> int:
        cpath = str(out_route_json).encode("utf-8") if out_route_json else b""
        return int(self.lib.xinxin_env_materialize(self.ptr, ctypes.c_size_t(env_idx), cpath))

    def collect_teacher_replays(
        self,
        n_episodes: int = 120,
        seed: int = 42,
        mutation_temp: float = 0.45,
        max_rows: int = 90_000,
    ) -> dict[str, np.ndarray]:
        g_buf = np.empty((max_rows, GLOBAL_DIM), dtype=np.float32)
        t_buf = np.empty((max_rows, MAX_TOKENS, ACTION_DIM), dtype=np.float32)
        c_buf = np.empty((max_rows, MAX_TOKENS, COORDS_DIM), dtype=np.float32)
        m_buf = np.empty((max_rows, MAX_TOKENS), dtype=np.uint8)
        ty_buf = np.empty((max_rows, MAX_TOKENS), dtype=np.uint8)
        a_buf = np.empty((max_rows,), dtype=np.int32)
        ep_hp = np.empty((n_episodes,), dtype=np.int64)
        ep_win = np.empty((n_episodes,), dtype=np.uint8)

        n = int(
            self.lib.xinxin_collect_teacher_data(
                self.ptr,
                ctypes.c_size_t(n_episodes),
                ctypes.c_uint64(seed),
                ctypes.c_float(mutation_temp),
                ctypes.c_size_t(max_rows),
                g_buf.ctypes.data_as(ctypes.POINTER(ctypes.c_float)),
                t_buf.ctypes.data_as(ctypes.POINTER(ctypes.c_float)),
                c_buf.ctypes.data_as(ctypes.POINTER(ctypes.c_float)),
                m_buf.ctypes.data_as(ctypes.POINTER(ctypes.c_uint8)),
                ty_buf.ctypes.data_as(ctypes.POINTER(ctypes.c_uint8)),
                a_buf.ctypes.data_as(ctypes.POINTER(ctypes.c_int32)),
                ep_hp.ctypes.data_as(ctypes.POINTER(ctypes.c_int64)),
                ep_win.ctypes.data_as(ctypes.POINTER(ctypes.c_uint8)),
            )
        )
        return {
            "global": g_buf[:n].copy(),
            "tokens": t_buf[:n].copy(),
            "coords": c_buf[:n].copy(),
            "mask": m_buf[:n].copy(),
            "types": ty_buf[:n].copy(),
            "actions": a_buf[:n].copy(),
            "ep_hps": ep_hp,
            "ep_wins": ep_win.astype(bool),
            "n_rows": n,
        }
