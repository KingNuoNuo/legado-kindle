#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""校验 tools/ 下硬编码共享目录的脚本是否都已被"并行期警告"覆盖.

背景: 远端构建机上的 /home/jinyu/legado-* 是共享目录, 并行会话同时使用会互相
覆盖源码与产物(破坏 L2 隔离). 主力脚本已加警告横幅, 其余人工一次性脚本按
全量扫描结论不加. 本脚本把这份清单固化, 防止以后有人新增硬编码共享目录的
脚本绕过扫描.

口径(为什么用宽口径):
  只匹配字面量 "/home/jinyu/legado-<crate>" 会漏掉"分段拼接"写法. 例如
  sync210.py 里是 cd /home/jinyu && ... legado-kindle-rs ..., 没有出现完整
  路径. 因此判定改为: 文件里既出现 /home/jinyu, 又出现 legado-<目录名>.
  例外: wt.py 用的是 /home/jinyu/wt/<slug>/ (独立目录, 不是共享目录), 排除.

用法:
  python tools/check_shared_dir_scripts.py            # 校验, 失败退出码 1
  python tools/check_shared_dir_scripts.py --list     # 只列清单(含豁免)
  python tools/check_shared_dir_scripts.py --fix-hint # 同校验, 额外打印怎么改
"""

import argparse
import os
import re
import sys

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOLS_DIR = os.path.join(REPO_ROOT, "tools")

# 宽口径: 同时出现 /home/jinyu 和 legado-<目录名> 即视为硬编码共享目录.
HOME_RE = re.compile(r"/home/jinyu")
LEGADO_DIR_RE = re.compile(r"legado-(kindle-rs|core|parse|ipc|engine|titan|worker)")

# wt.py 用的是 /home/jinyu/wt/<slug>/ 独立目录, 不是共享目录, 排除.
WHITELIST_NOT_SHARED = {"wt.py", "check_shared_dir_scripts.py"}

# 横幅标记: 4 个主力脚本开头用的固定字样.
BANNER_MARK = "并行期警告"

# 已带横幅的主力脚本(允许硬编码共享目录).
ALLOWLIST_WITH_BANNER = {
    "sync210.py",
    "test_unit210.sh",
    "build_main210.sh",
    "pull210.py",
}

# 其余人工一次性排查/测试脚本: 按全量扫描结论豁免(不加横幅).
EXEMPT_ONETIME = {
    "build_deploy_test.sh", "build_legado.sh", "build_rs.sh",
    "build_worker210.sh", "capture_main_screen.sh", "check_bin_md5.sh",
    "check_client.sh", "check_core.sh", "check_core2.sh", "check_core3.sh",
    "check_glibc.sh", "check_guest210.sh", "check_host_repo.sh",
    "check_kpm_hooks.sh", "check_kual.sh", "check_vera_scripts.sh",
    "check_worker_build.sh", "check210.sh", "check210b.sh", "check210c.sh",
    "check210d.sh", "check210e.sh", "chk_bin2.sh", "clean_guest_proc.sh",
    "clean_guest_proc2.sh", "deploy_cli210.sh", "emulator_test022.sh",
    "emulator_test023.sh", "fetch_fontdue.py", "find_command.sh",
    "inspect_proxy_cmd.sh", "kpm_test_remote.sh", "launcher_test_remote.sh",
    "make_core.py", "md5_bins210.sh", "pack_core.sh", "ref_info.sh",
    "ref_models.sh", "run_n20_emu.sh", "run_n20b_emu.sh", "run_n20c_emu.sh",
    "run_n22_emu.sh", "run_n23_emu.sh", "run_n23b_emu.sh", "run_n24_emu.sh",
    "run_n25_emu.sh", "run_n25b_emu.sh", "run_n27_emu.sh", "run_nav17_emu.sh",
    "run_probe.sh", "run_reader_epub.sh", "run_reader_epub26.sh",
    "run_script_test.sh", "run_web_online.sh", "setup_emu_epub.sh",
    "setup_emu_epub2.sh", "test_036_emu.sh", "test_anchor_emu.sh",
    "test_bookmark_emu.sh", "test_books_import.sh", "test_books_import3.sh",
    "test_books_ui.sh", "test_bright_emu.sh", "test_chrome_toc_emu.sh",
    "test_chrome_toc_emu2.sh", "test_icons_font.sh", "test_jipin_import.sh",
    "test_jipin_ui.sh", "test_layout_emu.sh", "test_live_loop.sh",
    "test_menu_close.sh", "test_p0_emulator.sh", "test_pageturn.sh",
    "test_quickbtn_emu.sh", "test_refresh030.sh", "test_refresh030b.sh",
    "test_run_sh.sh", "test_scheme_a.sh", "test_shelf8.sh",
    "test_syn_epub_emu.sh", "test_toolbar_emu.sh", "test_toolbar_final_emu.sh",
    "test_worker_emulator.sh", "ui_test2_remote.sh", "ui_test3_remote.sh",
    "verify_epub_final.sh", "which_glibc239.sh",
}


def is_hardcoded(text):
    return bool(HOME_RE.search(text) and LEGADO_DIR_RE.search(text))


def scan():
    hardcoded, with_banner, exempt, unknown = [], [], [], []
    if not os.path.isdir(TOOLS_DIR):
        return hardcoded, with_banner, exempt, unknown
    for name in sorted(os.listdir(TOOLS_DIR)):
        path = os.path.join(TOOLS_DIR, name)
        if not os.path.isfile(path) or not name.endswith((".py", ".sh")):
            continue
        if name in WHITELIST_NOT_SHARED:
            continue
        try:
            text = open(path, encoding="utf-8", errors="ignore").read()
        except OSError:
            continue
        if not is_hardcoded(text):
            continue
        hardcoded.append(name)
        if BANNER_MARK in text:
            with_banner.append(name)
        elif name in ALLOWLIST_WITH_BANNER:
            unknown.append((name, "在 ALLOWLIST_WITH_BANNER 里但缺少警告横幅"))
        elif name in EXEMPT_ONETIME:
            exempt.append(name)
        else:
            unknown.append((name, "新增的硬编码共享目录脚本(未在豁免清单中, 也未加警告横幅)"))
    return hardcoded, with_banner, exempt, unknown


def main():
    ap = argparse.ArgumentParser(description="校验硬编码共享目录的脚本是否已加警告横幅")
    ap.add_argument("--list", action="store_true", help="只列清单")
    ap.add_argument("--fix-hint", action="store_true", help="同校验, 额外打印修复建议")
    args = ap.parse_args()

    hardcoded, with_banner, exempt, unknown = scan()

    if args.list:
        print("硬编码共享目录的脚本: %d" % len(hardcoded))
        print("  带横幅(主力, 允许硬编码): %d -> %s" % (len(with_banner), ", ".join(with_banner) or "-"))
        print("  已豁免(人工一次性): %d" % len(exempt))
        print("  异常: %d" % len(unknown))
        for n, why in unknown:
            print("    - %s: %s" % (n, why))
        return 0

    if not unknown:
        print("OK: %d 个硬编码共享目录的脚本已全部覆盖"
              "(带横幅 %d, 已豁免 %d)" % (len(hardcoded), len(with_banner), len(exempt)))
        return 0

    print("FAIL: 发现 %d 个未覆盖的硬编码共享目录脚本:" % len(unknown))
    for n, why in unknown:
        print("  - tools/%s  %s" % (n, why))
    if args.fix_hint:
        print()
        print("修复方式(二选一):")
        print("  1) 改用 wt.py 全链路 (推荐): 删掉脚本里 /home/jinyu/legado-* 的硬编码,")
        print("     改走 python tools/wt.py sync/build/test/pull <slug>")
        print("  2) 确实需要保留该脚本: 在文件开头加警告横幅(参考 tools/sync210.py),")
        print("     并把文件名加入本脚本的 ALLOWLIST_WITH_BANNER")
    return 1


if __name__ == "__main__":
    sys.exit(main())
