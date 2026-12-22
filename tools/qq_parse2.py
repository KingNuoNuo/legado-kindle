import re, json
h = open(r'D:\deepseek\legado-kindle\tools\qqfile_page.html', encoding='utf-8', errors='replace').read()
urls = re.findall(r'https://multimedia\.qfile\.qq\.com/download\?[^"\\\s]+', h)
print('found', len(urls))
for u in urls[:5]: print(u[:400])
# also find nearby file ids
for m in re.finditer(r'"fileid":"([^"]+)"|"file_id":"([^"]+)"|"id":"([A-Za-z0-9_-]{20,})"', h):
    print('idlike', m.group(0)[:120])
open(r'D:\deepseek\legado-kindle\tools\qq_urls.txt','w',encoding='utf-8').write('\n'.join(urls))