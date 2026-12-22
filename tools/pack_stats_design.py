
import zipfile, os
base = r"D:/deepseek/legado-kindle"
out = os.path.join(base, "dist", "reading-stats-design.zip")
items = [
    (os.path.join(base, "design", "reading_stats_2026_mockup.png"), "reading-stats-design/reading_stats_2026_mockup.png"),
    (os.path.join(base, "design", "READING_STATS_DESIGN.md"), "reading-stats-design/READING_STATS_DESIGN.md"),
    (os.path.join(base, "tools", "mock_stats.py"), "reading-stats-design/tools/mock_stats.py"),
]
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for src, arc in items:
        z.write(src, arc)
print("zip", out, os.path.getsize(out))
with zipfile.ZipFile(out) as z:
    for n in z.namelist(): print("  ", n, z.getinfo(n).file_size)
