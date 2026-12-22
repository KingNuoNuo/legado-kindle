import urllib.request, urllib.parse, json, io, sys
from PIL import Image
base='http://10.0.0.147:1122'
def get(path, timeout=10):
    with urllib.request.urlopen(base+path, timeout=timeout) as r:
        return r.status, r.headers.get('Content-Type'), r.read()
st,ct,body=get('/')
print('index', st, ct, len(body), b'EINK READER' in body, flush=True)
st,ct,body=get('/bookshelf/list')
print('shelf', st, len(body), flush=True)
d=json.loads(body)
for b in d['data']:
    print(' book', b['name'], b['bookUrl'], b['chapterCount'], str(b.get('coverUrl',''))[:70], flush=True)
bid = next((b['bookUrl'] for b in d['data'] if '极品公子' in b['name']), d['data'][0]['bookUrl'])
st,ct,body=get('/cover?path='+urllib.parse.quote(bid))
print('cover', st, ct, len(body), flush=True)
try:
    im=Image.open(io.BytesIO(body)).convert('L')
    px=list(im.get_flattened_data())
    mean=sum(px)/len(px)
    std=(sum((v-mean)**2 for v in px)/len(px))**0.5
    print(' cover size', im.size, 'minmax', min(px), max(px), 'std', round(std,1), flush=True)
except Exception as e:
    print(' cover decode err', e, body[:80], flush=True)
st,ct,body=get('/file/list?path='+urllib.parse.quote('/mnt/us/books'))
print('filelist', st, len(body), body[:160], flush=True)
st,ct,body=get('/getBookSources')
print('sources', st, len(json.loads(body).get('data',[])), flush=True)
