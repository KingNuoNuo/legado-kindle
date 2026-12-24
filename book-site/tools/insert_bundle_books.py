# -*- coding: utf-8 -*-
import os, json, time, paramiko
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HOST = "40.233.123.183"; USER = "ubuntu"
PW = open(os.path.join(ROOT, ".secrets", "ssh_pass.txt"), encoding="utf-8").read().strip()
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(HOST, username=USER, password=PW, timeout=20, look_for_keys=False, allow_agent=False)
def run(cmd, check=True):
    stdin, stdout, stderr = c.exec_command(cmd, timeout=180)
    out = stdout.read().decode("utf-8", "replace"); err = stderr.read().decode("utf-8", "replace")
    code = stdout.channel.recv_exit_status()
    if out.strip(): print("$", cmd[:70], "->", out.strip()[:500])
    if err.strip() and code != 0: print("  err:", err.strip()[:400])
    if check and code != 0: raise RuntimeError("failed: " + cmd)
    return out

sftp = c.open_sftp()
sftp.put(os.path.join(ROOT, "deploy", "new_books.json"), "/tmp/new_books.json")
insert_py = """# -*- coding: utf-8 -*-
import json, sqlite3
books = json.load(open('/tmp/new_books.json', encoding='utf-8'))
db = sqlite3.connect('/opt/shiye/data/shiye.db')
cur = db.cursor()
for b in books:
    m = b['meta']
    cur.execute("SELECT id FROM books WHERE title=?", (m['title'],))
    row = cur.fetchone()
    if row:
        print('skip existing', m['title'], row[0]); continue
    cur.execute("INSERT INTO books(title,author,category,lang,description,source,source_url,license,format,word_count,chapter_count,cover_path,cover_hue) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
                (m['title'], m['author'], m['category'], m['lang'], m['description'], m['source'], m.get('source_url',''), m['license'], 'AZW3', m['word_count'], m['chapter_count'], '', 0))
    bid = cur.lastrowid
    cur.execute("UPDATE books SET cover_hue=? WHERE id=?", (int(bid * 7 % 9) * 40, bid))
    for i, ch in enumerate(b['chapters']):
        cur.execute("INSERT INTO chapters(book_id, idx, title, content, chars) VALUES(?,?,?,?,?)", (bid, i, ch['title'], ch['html'], ch['chars']))
    db.commit()
    print('inserted', bid, m['title'], 'chapters', len(b['chapters']))
db.close()
"""
with sftp.open("/tmp/insert_books.py", "w") as f: f.write(insert_py)
sftp.close()
run("sudo systemctl stop shiye")
run("python3 /tmp/insert_books.py")
run("rm -f /tmp/new_books.json /tmp/insert_books.py")
run("sudo systemctl start shiye && sleep 1 && systemctl is-active shiye")
run("curl -s http://127.0.0.1:18080/api/stats")
c.close()
