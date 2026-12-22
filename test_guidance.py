from guidance import assess,Hold,POSES,MIN_SPAN

for i,(x,y,w,h) in enumerate(POSES):
    for dx,dy in [(0,0),(w,h),(-w,-h)]:
        assert 'hint' not in assess(i,x+dx,y+dy,[])
    for dx,dy in [(w+.01,0),(-w-.01,0),(0,h+.01),(0,-h-.01)]:
        assert 'hint' in assess(i,x+dx,y+dy,[])
for i,sign,word in [(1,1,'left'),(2,-1,'right')]:
    far=assess(i,0,0,[])
    near=assess(i,sign*9,0,[])
    assert word in far['hint'] and 'little' in near['hint']
    assert near['turn'][0]==-sign*9 and near['turn'][1]==-sign*20
    assert 'centre' in assess(i,sign*30,0,[])['hint']
for i,sign,action,reverse in [(3,-1,'Lift','Lower'),(4,1,'Lower','Lift')]:
    assert action in assess(i,0,0,[])['hint']
    assert reverse in assess(i,0,24*sign,[])['hint']
assert 'distinct' in assess(5,15,7,[dict(dy=16,dp=4)])['hint']
assert 'eyes' in assess(1,19,0,[],'Open both eyes')['hint']
for i,t in enumerate(MIN_SPAN,7):
    assert 'hint' in assess(i,0,0,[],span=t-.001)
    assert 'hint' not in assess(i,0,0,[],span=t)
    assert 'hint' in assess(i,15,0,[],span=t)
hold=Hold()
def sample(x,t):
    info=assess(0,x,0,[])
    return hold.update(info,t),info.get('hold',0)
assert sample(0,0)==(False,18)
assert sample(1,.2)[1]>18 and sample(8,.4)[1]==18
assert sample(11,.6)==(False,0)
assert sample(0,.8)[1]==18 and sample(0,3)[1]==18
assert not hold.update({'hint':'Lost'},3.2)
assert [sample(0,4+i*.2)[0] for i in range(5)]==[False]*4+[True]
print('PASS pose bounds, mirror, proximity, overshoot, distinct views, expressions, drift, stale tracking and recovery')
