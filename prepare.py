"""Provision pinned dependencies and rebuild local viewer assets."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys

os.chdir(Path(__file__).resolve().parent)
HF = 'https://huggingface.co/google/'
GLR = HF+'glr-v4/resolve/e7139c988ea7c1c6f0fc481fc0a5d7198f0f217a/v4_0/tflite/glr_head_small/'
FILES = {
    'model.tflite': (HF+'gmr-v4/resolve/d035e2875e132e7b82924862c5e05974b041364c/v4_0/tflite/gmr_head/model.tflite','6ad55f8ce0404940b7ac1da758ec7a663f7b433de20f6d3146c41506ddf7e877'),
    'head.npz': (HF+'gnm-v4/resolve/8d61589a34a9d2edbaf29a36bf280421f3aab632/v4_0/gnm_head.npz','89bfb586614cf9baf7afbbe552877d6e96ea9d1877117fb8d01ebca0b0a2fc44'),
    'face.task': ('https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task','64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff'),
    'glr.tflite': (GLR+'model.tflite','3bc19356b095dd4973e9781c771eb0838787f7dc5c3e1544b56c7670d01cb174'),
    'glr.json': (GLR+'metadata.json','6e3426d4e9d84eeef0fc6fd29b00ed01ce7ea57d7da85e729a00c16bf41102b2'),
}
GNM = '69a73d4e70c0daacdb2af9e71cc8e52260868781'
run = subprocess.check_call
cache = Path(os.environ.get('GHOLA_MODEL_CACHE') or '.')
for name, (url, digest) in FILES.items():
    dst = Path(name)
    src = dst if dst.exists() else Path(name+'.part')
    if src != dst:
        if (cache/name).is_file():
            shutil.copyfile(cache/name, src)
        else:
            run(['curl','-fL','--retry','3','-o',str(src),url])
    with src.open('rb') as f:
        if hashlib.file_digest(f,'sha256').hexdigest() != digest:
            sys.exit(f'Invalid checksum for {src}. Move this file aside and retry setup.')
    if src != dst:
        src.replace(dst)

git = ['git','-C','.fitdeps']
if not Path('.fitdeps/.git').exists():
    run(['git','init','.fitdeps'])
if subprocess.run(git+['rev-parse','--verify','--quiet','HEAD']).returncode:
    run(git+['fetch','--depth=1','https://github.com/google/GNM.git',GNM])
    run(git+['checkout','--detach',GNM])
if subprocess.check_output(git+['rev-parse','HEAD'], text=True).strip() != GNM:
    sys.exit('Unexpected .fitdeps version. Move the directory aside and retry setup.')
run([sys.executable,'-B','-c','import solver'])
for script in ('topology.py','lips.py','prepare_sample.py'):
    run([sys.executable,'-B',script])
print('Ready. Run Start.cmd.')
