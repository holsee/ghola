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
