cd /home/jinyu
if [ ! -d fbink-src/.git ]; then git config --global url."https://github.com/".insteadOf "git@github.com:"; git clone --depth 1 https://github.com/NiLuJe/FBInk.git fbink-src 2>&1 | tail -3; fi
cd fbink-src
echo "== version/files =="; git log -1 --oneline; ls
echo "== MTK/hwtcon/kindle refs =="
grep -rn -i -E 'hwtcon|mtk|kindle.*mt|FBIOPAN|FBIOGET|FBIO' src include 2>/dev/null | head -80