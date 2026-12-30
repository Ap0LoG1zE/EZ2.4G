#!/usr/bin/env python3
"""2.4G 外设电量：入口。代码在 ez24 目录里，用法见 --help。"""
import sys

from ez24.app import main

if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
