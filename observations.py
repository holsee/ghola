from native import native
import numpy as np, cv2,json
from functools import lru_cache
from predict import Interpreter,mp
idx=np.array(json.load(open('glr.json'))['signatures'][0]['tasks'][0]['landmarks']['landmark_indices'])
@lru_cache
def glr():
    return native('glr') or Interpreter(model_path='glr.tflite',num_threads=4).get_signature_runner('serving_default')

def observe(frame,det):
    rgb=cv2.cvtColor(frame,cv2.COLOR_BGR2RGB)
    found=det.detect(mp.Image(image_format=mp.ImageFormat.SRGB,data=rgb))
    if not found.face_landmarks: raise ValueError('Bring your face into view')
    size=np.array(rgb.shape[1::-1])
    xy=np.array([(p.x,p.y) for p in found.face_landmarks[0]])*size
    center=(xy.min(0)+xy.max(0))/2
    side=np.ptp(xy,axis=0).max()
    scale=448/(1.2*side)
    crop=cv2.warpAffine(rgb,np.c_[np.eye(2)*scale,224-center*scale],(448,448))
    out=glr()(image=crop[None])
    points=(out['landmarks_pixel'][0]-224)/scale+center
    return points.astype('f'),out['landmarks_variances'].reshape(-1)/scale**2,size
