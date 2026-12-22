import sys, re, base64, gzip
src, dst = sys.argv[1], sys.argv[2]
s = open(src, 'rb').read().decode('ascii', 'ignore')
s = s.split('[rc=')[0]
raw = base64.b64decode(re.sub(r'[^A-Za-z0-9+/=]', '', s))
data = gzip.decompress(raw)
open(dst, 'wb').write(data)
print(dst, len(data))
