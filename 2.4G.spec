# -*- mode: python ; coding: utf-8 -*-
# 打包成文件夹：单文件版每次启动都要先解压几十 MB，会拖慢开机自启。
import os
import re

from PyInstaller.utils.win32 import versioninfo as vi

VERSION = (1, 2, 0, 0)
_TEXT = '.'.join(map(str, VERSION[:3]))
_INFO = vi.VSVersionInfo(
    ffi=vi.FixedFileInfo(filevers=VERSION, prodvers=VERSION),
    kids=[vi.StringFileInfo([vi.StringTable('080404B0', [
        vi.StringStruct('FileDescription', '2.4G 外设电量'),
        vi.StringStruct('ProductName', 'EZ2.4G'),
        vi.StringStruct('FileVersion', _TEXT),
        vi.StringStruct('ProductVersion', _TEXT)])]),
        vi.VarFileInfo([vi.VarStruct('Translation', [0x0804, 1200])])])

# 许可证要随程序一起分发；仓库里在同一层，本机在上一层
_TEXTS = [(p if os.path.exists(p) else os.path.join('..', p), '.')
          for p in ('LICENSE', 'THIRD_PARTY_NOTICES.md')]

a = Analysis(
    ['my_devices.py'],
    datas=_TEXTS,
    excludes=['tkinter', 'PySide6.QtNetwork', 'PySide6.QtQml', 'PySide6.QtQuick',
              'PySide6.QtSvg', 'PySide6.QtOpenGL', 'PySide6.QtPdf', 'unittest',
              'pydoc', 'ssl', '_ssl', 'sqlite3', 'asyncio', 'multiprocessing'],
    optimize=1,
)
# 用不到的 Qt 组件：软件 OpenGL、QML、网络、SVG、翻译和多余的图片格式
_DROP = re.compile(
    r'opengl32sw|Qt6(Qml|Quick|Network|Pdf|Svg|OpenGL|VirtualKeyboard)|'
    r'translations|plugins[\\/](imageformats|iconengines|tls|networkinformation|'
    r'generic|platforminputcontexts)|plugins[\\/]platforms[\\/](?!qwindows)|'
    r'libcrypto|libssl', re.I)
a.binaries = [b for b in a.binaries if not _DROP.search(b[0])]
a.datas = [d for d in a.datas if not _DROP.search(d[0])]

exe = EXE(PYZ(a.pure), a.scripts, [], exclude_binaries=True, name='2.4G',
          console=False, upx=False, icon=['app.ico'],
          version=_INFO)
COLLECT(exe, a.binaries, a.datas, name='2.4G', upx=False)
