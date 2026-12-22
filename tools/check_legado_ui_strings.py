import re
p=r'D:\deepseek\legado-kindle\kindle-legado-0.7.1\kindle-legado\bin\kindlehf\kindle-legado'
d=open(p,'rb').read()
for s in ['翻页动画','全刷频率','闪烁','排版','首行缩进','字号','行距','页面边距','阅读主题','段评','云同步','清屏']:
    b=s.encode('utf-8')
    pos=[]; start=0
    while True:
        i=d.find(b,start)
        if i<0: break
        pos.append(hex(i)); start=i+1
        if len(pos)>=6: break
    print(s, pos)
# view around each offset found for 全刷频率/闪烁/翻页动画
for s in ['翻页动画','全刷频率','闪烁']:
    b=s.encode('utf-8'); i=d.find(b)
    seg=d[max(0,i-160):i+160]
    print('===',s,'===')
    print(seg.decode('utf-8','replace'))
