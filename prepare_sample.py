"""Fit the synthetic identity once, then track each original video frame."""
from pathlib import Path
import cv2
import numpy as np
from server import process

assets = Path('public')
fit = process(Path('pilot-neutral.jpg').read_bytes(), '/camera-fit')
movie = cv2.VideoCapture(str(assets/'pilot.mp4'))
motion = assets/'motion.bin.part'
with motion.open('wb') as out:
    for index in range(241):
        ok, frame = movie.read()
        if not ok:
            raise ValueError(f'Cannot decode frame {index}')
        small = cv2.resize(frame, (640, 360), interpolation=cv2.INTER_AREA)
        blob = cv2.imencode('.jpg', small, [cv2.IMWRITE_JPEG_QUALITY,94])[1].tobytes()
        packet, gap = process(blob, '/track')
        if not np.isfinite(np.frombuffer(packet,'<f4')).all() or not np.isfinite(gap):
            raise ValueError(f'Invalid motion at frame {index}')
        out.write(packet)
        out.write(np.float32(gap).tobytes())
movie.release()
if motion.stat().st_size != 51565324 or len(fit) != 427860:
    raise ValueError('Unexpected sample packet size')
(assets/'neutral.bin').write_bytes(fit)
motion.replace(assets/'motion.bin')
