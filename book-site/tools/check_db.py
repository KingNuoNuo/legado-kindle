# -*- coding: utf-8 -*-
import sqlite3, os
db = sqlite3.connect(r"D:\deepseek\legado-kindle\book-site\data\shiye.db")
for bid in (2, 3, 4, 5):
    rows = db.execute("SELECT idx, title, chars FROM chapters WHERE book_id=? ORDER BY idx", (bid,)).fetchall()
    print("book", bid, "chapters", len(rows))
    print("  first:", [r[1][:22] for r in rows[:6]])
    print("  mid:", [r[1][:22] for r in rows[20:26]])
    print("  last:", [r[1][:22] for r in rows[-3:]])
    print("  short titles:", [(r[0], r[1][:16]) for r in rows if len(r[1]) < 6][:12])
