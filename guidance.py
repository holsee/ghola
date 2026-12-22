"""Camera-relative guidance. The input is unmirrored, the preview is mirrored."""
from math import hypot, isfinite

# Target yaw, pitch and half widths in degrees. Positive yaw is the user's left.
POSES = [(0,0,10,12), (20,0,9,8), (-20,0,9,8), (0,-15,9,8),
         (0,15,9,8), (15,12,8,6), (-15,-12,8,6)]
MIN_SPAN = [.25,.20,.22,.28,.15]
ACTIONS = ['Smile a little wider','Open your jaw a little more','Purse your lips more',
           'Close both eyes','Raise your eyebrows a little higher']


def assess(step, yaw, pitch, frames, neutral_issue='', span=0):
    if not all(map(isfinite,(yaw,pitch,span))):
        raise ValueError('Center one face inside the oval')
    x,y,w,h = POSES[step] if step < 7 else (0,0,14,13)
    info = dict(turn=[-yaw,-x,w], tilt=[pitch,y,h])
    dx,dy = yaw-x,pitch-y
    if abs(dx)>w or abs(dy)>h:
        horizontal = abs(dx)/w >= abs(dy)/h
        offset,target,limit = (dx,x,w) if horizontal else (dy,y,h)
        little = abs(offset)-limit <= 6
        if target == 0 or target*offset>0:
            # Overshoot: reverse toward centre, stopping as soon as in tolerance.
            if horizontal:
                hint='Ease back toward centre' if target else 'Face straight ahead'
            else:
                hint='Lower your chin' if offset<0 else 'Lift your chin'
                if little: hint+=' a little'
        elif horizontal:
            hint=('Turn a little further to your ' if little else 'Turn to your ')+('left' if dx<0 else 'right')
        else:
            hint=('Lift' if dy>0 else 'Lower')+' your chin'+(' a little more' if little else '')
        info['hint']=hint
    elif step < 7:
        if neutral_issue:
            info['hint']=neutral_issue
        elif step and any(hypot(yaw-f['dy'],pitch-f['dp'])<7 for f in frames):
            # Separate diagonal check views from the earlier turn or tilt.
            prior=min(frames,key=lambda f:hypot(yaw-f['dy'],pitch-f['dp']))
            if abs(x-prior['dy'])>abs(y-prior['dp']):
                info['hint']='Turn a little '+('left' if x>prior['dy'] else 'right')+' for a distinct view'
            else:
                info['hint']=('Lift' if y<prior['dp'] else 'Lower')+' your chin for a distinct view'
    else:
        required=MIN_SPAN[step-7]
        info['strength']=[span,required]
        if span<required: info['hint']=ACTIONS[step-7]
    return info


class Hold:
    def __init__(self):
        self.samples=[]

    def update(self,info,now):
        if 'hint' in info:
            self.samples.clear()
            return False
        if 'strength' in info:
            # Preserve single-frame expression peaks, especially blinks.
            return True
        x,y=info['turn'][0],info['tilt'][0]
        if self.samples and (now-self.samples[-1][0]>1.5 or
                             any(hypot(x-u,y-v)>6 for _,u,v in self.samples)):
            self.samples.clear()
        self.samples.append((now,x,y))
        fraction=min(len(self.samples)/5,(now-self.samples[0][0]+.15)/.85)
        if fraction>=1:
            return True
        info.update(hint='Hold still',hold=min(99,round(100*fraction)),ready=True)
        return False
