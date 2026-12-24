import zipfile, re, os
base = r"D:\deepseek\legado-kindle\book-site\seed\raw"
z = zipfile.ZipFile(os.path.join(base, "23962.epub"))
n = [x for x in z.namelist() if x.endswith("23962-0-11.txt.xhtml")][0]
raw = z.read(n).decode("utf-8","replace")
print("END:", raw[-1800:].replace("\n"," ")[:1500])
