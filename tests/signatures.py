"""Compare signed GMR and GLR tensors using one synthetic portrait."""
from time import perf_counter
import numpy as np
from native import native
from predict import Interpreter, cv2, detect, detector


def compare(kind, image, signature, tensor, path, threads):
    rust=native(kind)
    assert rust, 'Run the native build first'
    reference=Interpreter(model_path=path,num_threads=threads).get_signature_runner(signature)
    inputs={tensor:image[None]}
    for label,call in [('reference',reference),('rust',rust)]:
        for index in range(2):
            start=perf_counter()
            output=call(**inputs)
            print(kind,label,index,round(1000*(perf_counter()-start),2),'ms')
        if label=='reference':
            expected=output
        else:
            for key,x in output.items():
                error=np.max(np.abs(x-expected[key]))
                print(key,'max absolute error',error)
                np.testing.assert_allclose(x,expected[key],rtol=1e-5,atol=1e-4 if kind=='gmr' else .005)


with detector() as face:
    crop,*_=detect(face,cv2.imread('public/image_01.jpg'))
compare('glr',cv2.resize(crop,(448,448)),'serving_default','image','glr.tflite',4)
compare('gmr',crop,'inference','color_image','model.tflite',6)
