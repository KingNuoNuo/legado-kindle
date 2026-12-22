
import re
p = r"D:/deepseek/legado-kindle/kindle-legado-0.7.1/kindle-legado/bin/kindlehf/kindle-worker"
d = open(p, "rb").read()
i = d.find("作者　".encode("utf-8"))
print("idx", i)
seg = d[i-1500:i+1500].decode("utf-8","replace")
print(repr(seg))
