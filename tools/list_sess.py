import os, json, time
p = r'C:\Users\svp\.minimax\v2\sessions\2026\12\18\13-00-06-876-session_bXZzX2MwZDA2ZjM5YmI2NzQzOTliZDc5NDMyYzViMWUyMTUy'
for root, dirs, files in os.walk(p):
    for f in files:
        fp = os.path.join(root,f)
        print(os.path.relpath(fp,p), os.path.getsize(fp), time.strftime('%H:%M:%S', time.localtime(os.path.getmtime(fp))))