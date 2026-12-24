# -*- coding: utf-8 -*-
import os, shutil
venv_site = r"D:\deepseek\legado-kindle\book-site\.venv\Lib\site-packages"
dst = r"D:\deepseek\legado-kindle\book-site\vendor_py"
for n in ["imghdr"]:
    src = os.path.join(venv_site, n); target = os.path.join(dst, n)
    if os.path.isdir(src): shutil.copytree(src, target, ignore=shutil.ignore_patterns("__pycache__"))
    else: shutil.copy2(src, target)
print("vendor:", sorted(os.listdir(dst)))
