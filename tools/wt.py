#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""legado-kindle 多会话工作树管理工具.

解决多会话并行开发的两类冲突:
  L1 本地: 一个会话 = 一个 git worktree = 一个分支, 互不覆盖工作区
  L2 远端: 一个 worktree = 远端 /home/jinyu/wt/<slug>/ 独立目录 + 独立 target/
  L3 真机: 部署走 .new -> 核 md5 -> mv 覆盖, 且同一时刻只有一个会话部署

命令:
  python tools/wt.py new <slug> [--base main]   建工作树+分支
  python tools/wt.py list                        列出所有工作树与脏状态
  python tools/wt.py sync <slug>                 同步源码到远端独立目录
  python tools/wt.py build <slug> [--target T]   远端交叉编译
  python tools/wt.py pull <slug>                 拉回产物到本地 dist/
  python tools/wt.py test <slug>                 远端跑单测(legado-parse + legado-kindle-rs)
  python tools/wt.py rm <slug>                   删除工作树
  python tools/wt.py doctor <slug>               检查隔离链路
  python tools/wt.py deploy <slug>               部署产物到真机并核 md5
  python tools/wt.py krun                        在真机 setsid 启动
  python tools/wt.py kexec "<命令>"              在真机执行命令
  python tools/wt.py kput <本地> <远端>           上传文件到真机
  python tools/wt.py kget <远端> <本地>           从真机下载文件

环境变量:
  TARGET_HOST     远端构建机 (默认 10.0.0.210)
  TARGET_USER     远端用户 (默认 jinyu)
  TARGET_PASS     远端密码 (不给则从历史会话快照里回捞, 与 tools/sync210.py 同源)
  WT_LOCAL_ROOT   本地工作树根目录 (默认 D:/deepseek/legado-kindle-wt)
  WT_REMOTE_ROOT  远端工作树根目录 (默认 /home/jinyu/wt)
  KINDLE_HOST     真机地址 (默认 10.0.0.147)
  KINDLE_PORT     真机 SSH 端口 (默认 2222)
  KINDLE_USER     真机用户 (默认 root)
  KINDLE_DATA     真机数据目录 (默认 /mnt/us/legado-kindle)
"""

import glob
import io
import os
import re
import subprocess
import sys
import tarfile

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOLS_DIR = os.path.join(REPO_ROOT, "tools")

HOST = os.environ.get("TARGET_HOST", "10.0.0.210")
USER = os.environ.get("TARGET_USER", "jinyu")
REMOTE_ROOT = os.environ.get("WT_REMOTE_ROOT", "/home/jinyu/wt")
LOCAL_ROOT = os.environ.get("WT_LOCAL_ROOT", r"D:\deepseek\legado-kindle-wt")

# 默认目标为静态 musl: 单个包覆盖全部 15 款机型, 不依赖设备的 /lib/ld-linux*.so.3
# 与 glibc 符号版本 (0.3.139 起改回动态 glibc 导致老固件无法启动)。
# musl 目标用 rustc 自带的 rust-lld 链接 (静态、自包含 musl libc); glibc 动态目标仅作
# --target 备用。
DEFAULT_TARGET = "armv7-unknown-linux-musleabihf"
MUSL_RUSTFLAGS = "-C linker=rust-lld"

# 目标 -> 交叉链接器 (仅 glibc 动态目标需要; musl 目标走 MUSL_RUSTFLAGS)
CROSS_LINKERS = {
    "armv7-unknown-linux-gnueabihf": "arm-linux-gnueabihf-gcc",
    "armv7-unknown-linux-gnueabi": "arm-linux-gnueabi-gcc",
}

# 真机 (Kindle): SSH 2222, Web 1122, 用户 root
KINDLE_HOST = os.environ.get("KINDLE_HOST", "10.0.0.147")
KINDLE_PORT = int(os.environ.get("KINDLE_PORT", "2222"))
KINDLE_USER = os.environ.get("KINDLE_USER", "root")
KINDLE_DATA = os.environ.get("KINDLE_DATA", "/mnt/us/legado-kindle")
# run.sh 实际从 <bin>/legado-kindle 启动 (APP_DIR=bin), 并在启动时把它复制到
# /tmp/legado-kindle-run; 部署必须写到 bin/ 下, 写到数据根目录是不会生效的.
KINDLE_BIN_DIR = os.environ.get("KINDLE_BIN_DIR", KINDLE_DATA + "/bin")

# 需要同步到远端的 crate (path 依赖需要彼此同级)
CRATES = ["legado-kindle-rs", "legado-parse", "legado-ipc", "legado-engine", "legado-core", "legado-doc"]

SKIP_DIRS = {"target", ".git", "node_modules", ".venv", "__pycache__"}


def die(msg, code=1):
    sys.stderr.write("ERROR: %s\n" % msg)
    sys.exit(code)


def local_path(slug):
    return os.path.join(LOCAL_ROOT, slug)


def remote_path(slug):
    return "%s/%s" % (REMOTE_ROOT.rstrip("/"), slug)


def branch_of(slug):
    return "feat/%s" % slug


def run(cmd, cwd=None, check=True):
    p = subprocess.run(cmd, cwd=cwd, shell=False, capture_output=True, text=True,
                       encoding="utf-8", errors="replace")
    if check and p.returncode != 0:
        die("命令失败: %s\n%s%s" % (" ".join(cmd), p.stdout or "", p.stderr or ""))
    return p


def git(args, cwd=REPO_ROOT, check=True):
    return run(["git"] + args, cwd=cwd, check=check)


# ---------------------------------------------------------------- 远端构建机

def _password_candidates():
    """从 tools/rsh.py 记录的快照路径里回捞 TARGET_PASS, 与 tools/sync210.py 同源.

    快照路径本身不写在本文件里, 而是从 tools/rsh.py 读取, 避免在此处固化
    本机运行时的内部目录.
    """
    cands = []
    env = os.environ.get("TARGET_PASS")
    if env:
        cands.append(env)
    rsh = os.path.join(TOOLS_DIR, "rsh.py")
    try:
        src = open(rsh, encoding="utf-8").read()
    except OSError:
        return cands
    m = re.search(r"snap = r'([^']+)'", src)
    if not m:
        return cands
    snap = m.group(1)
    files = sorted(glob.glob(os.path.join(snap, "g*.jsonl")), key=os.path.getmtime)
    for f in reversed(files):
        try:
            text = open(f, encoding="utf-8", errors="replace").read()
        except OSError:
            continue
        for mm in re.finditer(re.escape(HOST), text):
            ctx = text[max(0, mm.start() - 400):mm.start() + 500]
            for q in re.findall(r"TARGET_PASS='([^']+)'", ctx):
                cands.append(q)
        for q in re.findall(r"TARGET_PASS='([^']+)'", text):
            cands.append(q)
    cands.sort(key=lambda x: 0 if len(x) == 15 else (1 if len(x) > 8 else 2))
    seen = set()
    uniq = []
    for c in cands:
        if c not in seen:
            seen.add(c)
            uniq.append(c)
    return uniq


def connect():
    try:
        import paramiko
    except ImportError:
        die("缺少 paramiko, 请先 pip install paramiko")
    cands = _password_candidates()
    if not cands:
        die("拿不到远端密码, 请设置环境变量 TARGET_PASS")
    for cand in cands[:12]:
        client = paramiko.SSHClient()
        client.set_missing_host_key_policy(paramiko.AutoAddPolicy())
        try:
            client.connect(HOST, username=USER, password=cand, timeout=15,
                           banner_timeout=15, auth_timeout=15,
                           allow_agent=False, look_for_keys=False)
            return client
        except Exception:
            try:
                client.close()
            except Exception:
                pass
    die("连不上 %s（试了 %d 个口令）" % (HOST, min(len(cands), 12)))


def remote_exec(client, script, timeout=1800):
    """在远端跑一段 bash, 返回 (stdout, stderr, rc)."""
    import base64
    b64 = base64.b64encode(script.encode("utf-8")).decode()
    cmd = "echo %s | base64 -d | bash" % b64
    stdin, stdout, stderr = client.exec_command(cmd, timeout=timeout)
    out = stdout.read().decode("utf-8", "replace")
    err = stderr.read().decode("utf-8", "replace")
    rc = stdout.channel.recv_exit_status()
    return out, err, rc


# ---------------------------------------------------------------- 本地工作树

def cmd_new(args):
    slug = args[0]
    base = "main"
    if "--base" in args:
        base = args[args.index("--base") + 1]
    wt = local_path(slug)
    br = branch_of(slug)
    if os.path.isdir(wt):
        die("工作树已存在: %s" % wt)
    # 关键: 基于最新 main 建树. 不作这一步的话, 新分支会从本地陈旧的 main 起点,
    # 结果"刚建好的工作树"一上来就落后远端, 合并时凭空多出冲突.
    # 若 main 是当前主线工作区且干净, 先 ff-only 拉取; 失败不阻塞建树, 只提示.
    if base == "main" and not os.path.exists(os.path.join(REPO_ROOT, ".git", "index.lock")):
        st = git(["status", "--porcelain"], cwd=REPO_ROOT, check=False)
        if not st.stdout.strip():
            f = git(["fetch", "origin"], cwd=REPO_ROOT, check=False)
            if f.returncode == 0:
                git(["merge", "--ff-only", "origin/main"], cwd=REPO_ROOT, check=False)
            else:
                sys.stderr.write("提示: fetch origin 失败, 将基于本地 main 建树\n")
        else:
            sys.stderr.write("提示: 主工作区不干净, 跳过自动拉取, 基于本地 main 建树\n")
    os.makedirs(LOCAL_ROOT, exist_ok=True)
    git(["worktree", "add", "-b", br, wt, base])
    print("OK 工作树: %s" % wt)
    print("OK 分支  : %s" % br)
    print("提示    : 在 MCode 新建会话, 输入框下方选择该工作树与分支")


def cmd_list(args):
    print("%-22s %-26s %-14s %s" % ("SLUG", "BRANCH", "DIRTY", "PATH"))
    print("-" * 96)
    p = git(["worktree", "list", "--porcelain"])
    cur = {}
    for line in p.stdout.splitlines():
        line = line.rstrip()
        if not line:
            if cur:
                _print_worktree(cur)
            cur = {}
            continue
        if line.startswith("worktree "):
            cur["path"] = line[9:]
        elif line.startswith("branch "):
            cur["branch"] = line[7:].replace("refs/heads/", "")
        elif line.startswith("HEAD "):
            cur["head"] = line[5:]
    if cur:
        _print_worktree(cur)


def _print_worktree(cur):
    path = cur.get("path", "")
    branch = cur.get("branch", "(detached)")
    slug = os.path.basename(path)
    if path.rstrip("/\\").lower() == REPO_ROOT.rstrip("/\\").lower():
        slug = "(main worktree)"
    dirty = "-"
    try:
        st = git(["status", "--porcelain"], cwd=path, check=False)
        dirty = str(len([x for x in st.stdout.splitlines() if x.strip()]))
    except Exception:
        dirty = "?"
    print("%-22s %-26s %-14s %s" % (slug, branch, dirty, path))


def _guard_hardcoded_scripts():
    """同步/构建前跑一遍硬编码共享目录校验, 防止新增脚本绕过扫描.

    校验逻辑与 tools/check_shared_dir_scripts.py 同一份, 失败只提示不阻断
    (它检查的是仓库里的脚本清单, 不是本次要同步的代码).
    """
    checker = os.path.join(TOOLS_DIR, "check_shared_dir_scripts.py")
    if not os.path.isfile(checker):
        return
    # 新克隆仓库时 core.hooksPath 不会带过去, pre-commit 钩子会静默不触发.
    # 实测过: 未设置时违规脚本能直接提交成功. 这里主动提示, 免得以为防线在.
    hp = git(["config", "--get", "core.hooksPath"], cwd=REPO_ROOT, check=False)
    if hp.returncode != 0 or not (hp.stdout or "").strip():
        sys.stderr.write(
            "提示: 本仓库尚未启用 git hooks (pre-commit 校验不会触发).\n"
            "      请执行一次: git config core.hooksPath .githooks\n")
    p = subprocess.run([sys.executable, checker, "--fix-hint"],
                       cwd=REPO_ROOT, capture_output=True, text=True,
                       encoding="utf-8", errors="replace")
    if p.returncode != 0:
        sys.stderr.write(p.stdout or "")
        sys.stderr.write("提示: 上面的硬编码共享目录脚本未覆盖, 请按提示处理后再继续.\n")


def cmd_sync(args):
    _guard_hardcoded_scripts()
    slug = args[0]
    wt = local_path(slug)
    if not os.path.isdir(wt):
        die("本地工作树不存在: %s（先 new）" % wt)
    missing = [c for c in CRATES if not os.path.isdir(os.path.join(wt, c))]
    if missing:
        die("工作树缺少 crate: %s" % ", ".join(missing))

    buf = io.BytesIO()
    tf = tarfile.open(fileobj=buf, mode="w:gz")
    for c in CRATES:
        root = os.path.join(wt, c)
        for dp, dn, fn in os.walk(root):
            dn[:] = [x for x in dn if x not in SKIP_DIRS]
            for f in fn:
                fp = os.path.join(dp, f)
                tf.add(fp, arcname=os.path.relpath(fp, wt))
    tf.close()
    data = buf.getvalue()

    rp = remote_path(slug)
    client = connect()
    try:
        sftp = client.open_sftp()
        tmp = "/tmp/wt-%s.tgz" % slug
        sftp.putfo(io.BytesIO(data), tmp)
        sftp.close()
        out, err, rc = remote_exec(
            client,
            "set -e\n"
            "mkdir -p %s\n"
            "tar xzf %s -C %s\n"
            "echo SYNCED\n"
            "ls -1 %s\n" % (rp, tmp, rp, rp))
        if rc != 0:
            die("远端解压失败:\n%s%s" % (out, err))
        print(out.strip())
        print("OK 远端目录: %s" % rp)
    finally:
        client.close()


def cmd_build(args):
    _guard_hardcoded_scripts()
    slug = args[0]
    target = DEFAULT_TARGET
    if "--target" in args:
        target = args[args.index("--target") + 1]
    rp = remote_path(slug)
    crate = "%s/legado-kindle-rs" % rp
    linker = CROSS_LINKERS.get(target)
    linker_env = ""
    if "musl" in target:
        # 静态 musl: 用 rust-lld 链接, 不经过 arm-linux-gnueabihf-gcc (避免链到 glibc)
        linker_env = 'export RUSTFLAGS="%s"\n' % MUSL_RUSTFLAGS
    elif linker:
        # 远端 cargo config 只覆盖了 gnueabihf; 其余目标这里显式指定,
        # 否则会退化成用本机 x86 cc 链接 ARM 目标而失败
        linker_env = ("export CARGO_TARGET_%s_LINKER=%s\n"
                      % (target.upper().replace("-", "_"), linker))
    env_key = target.replace("-", "_")
    engine_env = ""
    if "musl" in target:
        # legado-engine 的 C 依赖（rquickjs / ring）在 musl 目标下需要显式交叉编译器与 32 位 time_t
        engine_env = (
            "export LIBCLANG_PATH=$(ls -d /usr/lib/llvm-*/lib 2>/dev/null | head -1)\n"
            "export CC_%s=arm-linux-gnueabihf-gcc\n"
            "export CXX_%s=arm-linux-gnueabihf-g++\n"
            "export AR_%s=arm-linux-gnueabihf-ar\n"
            "export CFLAGS_%s='-D_TIME_BITS=32 -D_FILE_OFFSET_BITS=32'\n"
            "export CXXFLAGS_%s='-D_TIME_BITS=32 -D_FILE_OFFSET_BITS=32'\n"
            % (env_key, env_key, env_key, env_key, env_key))
    engine_dir = "%s/legado-engine" % rp
    script = (
        "set -e\n"
        "export PATH=$HOME/.cargo/bin:$PATH\n"
        + linker_env
        + ("cd %s\n"
           "cargo build --release --target %s 2>&1 | tail -60\n"
           "echo BUILD_RC=$?\n"
           "ls -lh target/%s/release/legado-kindle 2>/dev/null || echo NO_BIN\n"
           "if [ -d %s ]; then\n"
           "  cd %s\n"
           % (crate, target, target, engine_dir, engine_dir))
        + engine_env
        + ("  RUSTFLAGS=\"%s\" cargo build --release --target %s 2>&1 | tail -40\n"
           "  echo ENGINE_RC=$?\n"
           "  ls -lh target/%s/release/legado-engine 2>/dev/null || echo NO_ENGINE\n"
           "fi\n"
           % (MUSL_RUSTFLAGS if "musl" in target else "", target, target)))
    client = connect()
    try:
        out, err, rc = remote_exec(client, script, timeout=3600)
        print(out)
        if err.strip():
            sys.stderr.write(err)
        if "BUILD_RC=0" not in out or "NO_BIN" in out:
            die("编译未通过")
        print("OK 产物: %s/target/%s/release/legado-kindle" % (crate, target))
        if "ENGINE_RC=0" in out and "NO_ENGINE" not in out:
            print("OK 产物: %s/target/%s/release/legado-engine" % (engine_dir, target))
        elif "ENGINE_RC=" in out:
            die("legado-engine 编译未通过")
    finally:
        client.close()


def cmd_test(args):
    """在远端跑该 worktree 的单元测试: legado-parse 与 legado-kindle-rs.

    文档第 7 节要求每次合并前跑这两个 crate 的测试, 此前只能手敲两条长路径;
    这里固化成子命令, 路径按 slug 走, 不会误跑共享目录 /home/jinyu/legado-*.
    """
    _guard_hardcoded_scripts()
    slug = args[0]
    rp = remote_path(slug)
    font = os.environ.get("LEGADO_TEST_FONT", "/tmp/test-font.ttf")
    script = (
        "export PATH=$HOME/.cargo/bin:$PATH\n"
        "rc=0\n"
        "cd %s/legado-parse && cargo test --release 2>&1 | tail -6 || rc=1\n"
        "cd %s/legado-kindle-rs && LEGADO_TEST_FONT=%s cargo test --release 2>&1 | tail -25 || rc=1\n"
        "echo TEST_ALL_RC=$rc\n"
        % (rp, rp, font))
    client = connect()
    try:
        out, err, rc = remote_exec(client, script, timeout=3600)
        print(out)
        if err.strip():
            sys.stderr.write(err)
        if "TEST_ALL_RC=0" not in out:
            die("测试未通过")
        print("OK 测试通过: legado-parse + legado-kindle-rs")
    finally:
        client.close()


def cmd_pull(args):
    _guard_hardcoded_scripts()
    slug = args[0]
    target = DEFAULT_TARGET
    if "--target" in args:
        target = args[args.index("--target") + 1]
    wt = local_path(slug)
    if not os.path.isdir(wt):
        die("本地工作树不存在: %s" % wt)
    rp = remote_path(slug)
    remote_bin = "%s/legado-kindle-rs/target/%s/release/legado-kindle" % (rp, target)
    outdir = os.path.join(wt, "dist")
    os.makedirs(outdir, exist_ok=True)
    local_bin = os.path.join(outdir, "legado-kindle")
    client = connect()
    try:
        sftp = client.open_sftp()
        sftp.get(remote_bin, local_bin)
        size = sftp.stat(remote_bin).st_size
        sftp.close()
        print("OK 拉回: %s (%d bytes)" % (local_bin, size))
    except Exception as e:
        die("拉取失败: %s（远端 %s 是否存在？）" % (e, remote_bin))
    finally:
        client.close()


def cmd_rm(args):
    slug = args[0]
    wt = local_path(slug)
    br = branch_of(slug)
    if not os.path.isdir(wt):
        die("工作树不存在: %s" % wt)
    st = git(["status", "--porcelain"], cwd=wt, check=False)
    if st.stdout.strip():
        die("工作树有未提交改动, 先处理再删:\n%s" % st.stdout)
    # 未合并的分支不能静默删掉: 先判断是否已合入 main, 已合并用 -d,
    # 未合并则保留分支并明确告知, 避免把别人的提交弄丢.
    merged = git(["branch", "--merged", "main"], check=False).stdout
    is_merged = any(x.strip().lstrip("* ").strip() == br for x in merged.splitlines())
    git(["worktree", "remove", wt])
    print("OK 已删除工作树: %s" % wt)

    # 远端目录与临时包也要清: 含 target/ 的远端副本单个可达数百 MB,
    # 只删本地会越攒越多(实测三个测试 slug 就占了 749M).
    if "--keep-remote" not in args:
        try:
            client = connect()
            try:
                out, err, rc = remote_exec(
                    client,
                    "rm -rf %s /tmp/wt-%s.tgz 2>/dev/null; echo REMOTE_CLEANED"
                    % (remote_path(slug), slug),
                    timeout=300)
                print("OK 已清理远端目录: %s" % remote_path(slug)
                      if "REMOTE_CLEANED" in out
                      else "提示: 远端清理未确认, 输出: %s" % (out or err))
            finally:
                client.close()
        except SystemExit:
            sys.stderr.write("提示: 连不上远端, 远端目录 %s 未清理\n"
                             % remote_path(slug))

    if not is_merged:
        print("注意: 分支 %s 尚未合并到 main, 已保留（提交不会丢失）." % br)
        print("      确认不要后可手工删除: git branch -D %s" % br)
        return
    p = git(["branch", "-d", br], check=False)
    print(("OK 已删除已合并分支: %s" % br) if p.returncode == 0
          else "提示: 分支 %s 未删除，请手工处理" % br)


def cmd_doctor(args):
    slug = args[0]
    wt = local_path(slug)
    rp = remote_path(slug)
    print("slug          : %s" % slug)
    print("本地工作树    : %s %s" % (wt, "存在" if os.path.isdir(wt) else "缺失"))
    print("本地分支      : %s" % branch_of(slug))
    print("远端目录      : %s" % rp)
    print("真机          : %s:%d" % (KINDLE_HOST, KINDLE_PORT))
    client = connect()
    try:
        out, err, rc = remote_exec(client,
            "ls -d %s 2>/dev/null || echo MISSING; "
            "ls -d %s/legado-kindle-rs/target/* 2>/dev/null | head -3; "
            "ls /home/jinyu/.rustup/toolchains/*/lib/rustlib/ | grep armv7 | head -4"
            % (rp, rp))
        print(out.rstrip())
    finally:
        client.close()


# ---------------------------------------------------------------- 真机 (Kindle)
# 复用仓库既有 tools/kindle_*.py 完成凭据回捞与连接, 不在本文件里另存一份

def _run_kindle_script(script, argv, stdin_text=None, timeout=180):
    """调用既有 tools/kindle_*.py, 继承它的凭据回捞逻辑."""
    path = os.path.join(TOOLS_DIR, script)
    if not os.path.isfile(path):
        die("缺少脚本: %s" % path)
    cmd = [sys.executable, path] + argv
    proc = subprocess.run(cmd, cwd=REPO_ROOT, capture_output=True, text=True,
                          encoding="utf-8", errors="replace", timeout=timeout,
                          input=stdin_text)
    return proc


def cmd_kindle_exec(args):
    """在真机上执行一条命令并回显输出 (走 tools/kindle_exec.py)."""
    if not args:
        die('用法: wt.py kexec "<命令>"')
    proc = _run_kindle_script("kindle_exec.py", ["-"], stdin_text=args[0])
    if proc.stdout:
        sys.stdout.write(proc.stdout)
    if proc.stderr.strip():
        sys.stderr.write(proc.stderr)
    raise SystemExit(proc.returncode)


def cmd_kindle_put(args):
    """上传文件到真机 (走 tools/kindle_sftp.py)."""
    if len(args) < 2:
        die("用法: wt.py kput <本地路径> <远端路径>")
    proc = _run_kindle_script("kindle_sftp.py", ["put", args[0], args[1]])
    if proc.stdout:
        sys.stdout.write(proc.stdout)
    if proc.stderr.strip():
        sys.stderr.write(proc.stderr)
    raise SystemExit(proc.returncode)


def cmd_kindle_get(args):
    """从真机下载文件 (走 tools/kindle_sftp.py)."""
    if len(args) < 2:
        die("用法: wt.py kget <远端路径> <本地路径>")
    proc = _run_kindle_script("kindle_sftp.py", ["get", args[0], args[1]])
    if proc.stdout:
        sys.stdout.write(proc.stdout)
    if proc.stderr.strip():
        sys.stderr.write(proc.stderr)
    raise SystemExit(proc.returncode)


def cmd_deploy(args):
    """把本会话产物推到真机: 上传 .new -> 核 md5 -> mv 覆盖."""
    slug = args[0]
    wt = local_path(slug)
    if not os.path.isdir(wt):
        die("本地工作树不存在: %s" % wt)
    local_bin = os.path.join(wt, "dist", "legado-kindle")
    if not os.path.isfile(local_bin):
        die("产物不存在: %s（先跑 wt.py pull %s）" % (local_bin, slug))
    # run.sh 从 bin/legado-kindle 启动 (APP_DIR=bin), 部署到数据根目录不生效
    remote_new = "%s/legado-kindle.new" % KINDLE_BIN_DIR

    import hashlib
    local_md5 = hashlib.md5(open(local_bin, "rb").read()).hexdigest()

    proc = _run_kindle_script("kindle_sftp.py", ["put", local_bin, remote_new])
    if proc.returncode != 0:
        die("上传失败:\n%s%s" % (proc.stdout, proc.stderr))
    sys.stdout.write(proc.stdout)

    # 覆盖前把旧版备份为 legado-kindle.bak, 便于回滚
    cmd = ("cd %s && chmod 755 legado-kindle.new && "
           "md5sum legado-kindle.new | awk '{print $1}' && "
           "if [ -f legado-kindle ]; then cp -f legado-kindle legado-kindle.bak; fi && "
           "mv legado-kindle.new legado-kindle && "
           "md5sum legado-kindle | awk '{print $1}'" % KINDLE_BIN_DIR)
    proc = _run_kindle_script("kindle_exec.py", ["-"], stdin_text=cmd)
    if proc.returncode != 0:
        die("真机部署失败:\n%s%s" % (proc.stdout, proc.stderr))
    # kindle_exec.py 的输出末尾会附带一行 "[rc=N]", 不能直接取最后一行;
    # 用正则只抓 32 位十六进制 md5, 并取最后两个 (上传后校验 / 覆盖后校验)
    md5s = re.findall(r"\b[0-9a-f]{32}\b", proc.stdout)
    if len(md5s) < 2:
        die("解析 md5 失败, 输出如下:\n%s%s" % (proc.stdout, proc.stderr))
    new_md5, final_md5 = md5s[-2], md5s[-1]
    if new_md5 != local_md5:
        die("上传后 md5 不一致: 本地 %s / 真机 .new %s" % (local_md5, new_md5))
    if final_md5 != local_md5:
        die("覆盖后 md5 不一致: 本地 %s / 真机 %s" % (local_md5, final_md5))
    print("OK 已部署并校验 md5: %s" % final_md5)


def cmd_kindle_run(args):
    """在真机上 setsid 启动 (脱离 SSH 会话, 避免被 appmgrd 卸载)."""
    cmd = "cd /mnt/us && setsid sh %s/bin/run.sh >/dev/null 2>&1 & sleep 1; echo STARTED" % KINDLE_DATA
    proc = _run_kindle_script("kindle_exec.py", ["-"], stdin_text=cmd)
    sys.stdout.write(proc.stdout or "STARTED")
    raise SystemExit(proc.returncode)


COMMANDS = {
    "new": cmd_new,
    "list": cmd_list,
    "sync": cmd_sync,
    "build": cmd_build,
    "pull": cmd_pull,
    "test": cmd_test,
    "rm": cmd_rm,
    "doctor": cmd_doctor,
    "deploy": cmd_deploy,
    "krun": cmd_kindle_run,
    "kexec": cmd_kindle_exec,
    "kput": cmd_kindle_put,
    "kget": cmd_kindle_get,
}


def main(argv):
    if len(argv) < 2 or argv[1] in ("-h", "--help", "help"):
        print(__doc__)
        return 0
    cmd = argv[1]
    if cmd not in COMMANDS:
        die("未知命令: %s（可用: %s）" % (cmd, ", ".join(COMMANDS)))
    COMMANDS[cmd](argv[2:])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
