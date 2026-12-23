"""Compatibility adapter for the persistent Rust LiteRT processes."""
import atexit
import os
from pathlib import Path
from subprocess import Popen, PIPE
import sys
import threading

import numpy as np


def native(kind):
    path = Path('target/inference.exe')
    if not path.exists() or os.getenv('GHOLA_REFERENCE'):
        return None
    side, outputs = {
        'gmr': (252, [('identity.coefficients', (253,)), ('expression.coefficients', (383,)),
                      ('rotations.rotmats', (4, 3, 3))]),
        'glr': (448, [('landmarks_pixel', (729, 2)), ('landmarks_variances', (729, 1))])
    }[kind]
    env = os.environ.copy()
    env['PATH'] = str(Path(sys.prefix, 'Lib/site-packages/ai_edge_litert')) + os.pathsep + env['PATH']
    proc = Popen([path.resolve(), kind], stdin=PIPE, stdout=PIPE, env=env)
    lock = threading.Lock()

    @atexit.register
    def close():
        proc.stdin.close()
        proc.wait()

    def predict(**kwargs):
        image, = kwargs.values()
        if image.shape != (1, side, side, 3) or image.dtype != np.uint8:
            raise ValueError('Invalid RGB crop')
        with lock:
            proc.stdin.write(image.tobytes())
            proc.stdin.flush()
            return {key: np.frombuffer(proc.stdout.read(4 * int(np.prod(shape))), '<f4')
                    .reshape(1, *shape).copy() for key, shape in outputs}
    return predict


class Mesh:
    """Keep the Rust thread-local model arena on a single executor thread."""
    def __init__(self, arrays, clips):
        import ctypes
        from concurrent.futures import ThreadPoolExecutor
        self.pool = ThreadPoolExecutor(max_workers=1)
        self.lib = ctypes.CDLL(str(Path('target/ghola.dll').resolve()))
        self.lib.buffer.restype = ctypes.POINTER(ctypes.c_float)
        self.lib.compute.argtypes = [ctypes.c_bool]
        for name in ('compute', 'observe', 'train', 'track'):
            getattr(self.lib, name).restype = None
        self.pool.submit(self.load, arrays, clips).result()

    def load(self, arrays, clips):
        model = 53475*254 + 53463*383
        arena = np.ctypeslib.as_array(self.lib.buffer(), shape=(model+672+106965,))
        offset = 0
        for key in ('template_vertex_positions','template_joint_positions',
                    'vertex_identity_basis','joint_identity_basis','expression_basis'):
            values = arrays[key].ravel()
            arena[offset:offset+len(values)] = values
            offset += len(values)
        if offset != model:
            raise ValueError('Unexpected GNM model layout')
        self.inputs = arena[model:model+672]
        self.packet = arena[model+672:]
        for clip in clips:
            for blend, expr in zip(clip['b'], clip['expr'], strict=True):
                self.inputs[:52] = blend
                self.inputs[52:435] = expr
                self.lib.observe()
        self.lib.train()

    def predict(self, mode, *args):
        return self.pool.submit(self._run, mode, *args).result()

    def _run(self, mode, *args):
        if mode == 'track':
            blend, pose = args
            self.inputs[:52] = blend
            self.inputs[645:654] = pose.ravel()
            self.lib.track()
        else:
            identity, expr, rotations = args
            self.inputs[:253] = identity
            self.inputs[253:636] = expr
            self.inputs[636:] = rotations.ravel()
            self.lib.compute(True)
        result = self.packet if mode == 'fit' else self.packet[53475:]
        if not np.isfinite(result).all():
            raise ValueError('Invalid fit')
        return result.tobytes()
