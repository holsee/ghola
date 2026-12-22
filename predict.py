import cv2
import mediapipe as mp
import numpy as np
from ai_edge_litert.interpreter import Interpreter

def detector(num_faces=1):
    v = mp.tasks.vision
    return v.FaceLandmarker.create_from_options(v.FaceLandmarkerOptions(
        base_options=mp.tasks.BaseOptions(model_asset_path='face.task'),
        num_faces=num_faces, output_face_blendshapes=True, output_facial_transformation_matrixes=True))

def aperture(xy):
    # Signed inner-lip separations perpendicular to the mouth, scaled by eye span.
    along=xy[291]-xy[61]
    normal=np.array([-along[1],along[0]])/max(1,np.linalg.norm(along))
    gaps=(xy[[14,87,317]]-xy[[13,82,312]])@normal
    return float(np.median(gaps)/max(1,np.linalg.norm(xy[33]-xy[263])))

def detect(det, frame, *, with_gap=False):
    rgb = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)
    found = det.detect(mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb))
    if not found.face_landmarks:
        return None
    if len(found.face_landmarks)>1: raise ValueError("Only one face should be in view")
    xy = np.array([(p.x,p.y) for p in found.face_landmarks[0]]) * rgb.shape[1::-1]
    center = (xy.max(0)+xy.min(0))/2
    scale = 252/(1.2*np.ptp(xy,axis=0).max())
    crop = cv2.warpAffine(rgb, np.c_[np.eye(2)*scale,126-center*scale], (252,252),
                          borderMode=cv2.BORDER_REPLICATE)
    result=crop, np.array([b.score for b in found.face_blendshapes[0]]), found.facial_transformation_matrixes[0][:3,:3]
    return (*result,aperture(xy)) if with_gap else result

def infer(run,crop):
    r = run(color_image=crop[None])
    identity = r['identity.coefficients'][0]
    identity *= min(1,1.5/max(1e-6,np.sqrt(np.mean(identity**2))))
    return identity,r['expression.coefficients'][0],r['rotations.rotmats'][0]

if __name__=='__main__':
    run = Interpreter(model_path='model.tflite',num_threads=6).get_signature_runner('inference')
    with detector() as det:
        for i in range(1,5):
            name = f'image_{i:02}'
            crop,_,_ = detect(det,cv2.imread('public/'+name+'.jpg'))
            identity,expr,rot = infer(run,crop)
            print(name,identity.std(),expr.std(),rot[1])
            np.savez(name,identity=identity,expr=expr,rot=rot)
        for i in range(1,5):
            cap = cv2.VideoCapture(f'.fitdeps/gnm/prediction/fitter/sample_data/video/set_{i:02}/clip_01.mp4')
            frames=[]
            while True:
                ok, frame = cap.read()
                if not ok: break
                result=detect(det,frame)
                if result is None: continue
                crop,b,pose=result
                identity,expr,rot=infer(run,crop)
                frames.append((b,pose,identity,expr,rot))
            cap.release()
            if not frames:
                raise ValueError(f'No tracked frames for clip {i}. Run setup first.')
            print(i,len(frames))
            np.savez(f'clip{i}',**dict(zip(['b','pose','identity','expr','rot'],map(np.array,zip(*frames)))))
