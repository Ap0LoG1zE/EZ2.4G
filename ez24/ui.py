"""界面：从托盘弹出的 Windows 11 风格浮层。

亚克力由系统合成引擎绘制（见 acrylic.py）；阴影和描边按系统快速设置面板实测的
参数绘制，全部带抗锯齿。
"""
from __future__ import annotations

import ctypes
import ctypes.wintypes as wt
import json
import math
import time
import webbrowser
from typing import Callable, Optional

from PySide6.QtCore import (QEasingCurve, QEvent, QObject, QPointF, QRect, QRectF, QSize,
                            Qt, QTimer, Signal)
from PySide6.QtGui import (QColor, QFont, QFontMetricsF, QGuiApplication, QImage,
                           QLinearGradient, QPainter, QPainterPath, QPalette, QPen)
from PySide6.QtWidgets import (QAbstractButton, QApplication, QFileDialog,
                               QGraphicsOpacityEffect, QGridLayout, QHBoxLayout,
                               QLabel, QLineEdit, QMenu, QScrollArea, QSpinBox, QToolTip,
                               QVBoxLayout, QWidget)

from . import acrylic, backend as be
from .backend import Reading
from .capture import CaptureSession
from .tray import level_color

user32 = ctypes.WinDLL("user32")
dwmapi = ctypes.WinDLL("dwmapi")
user32.SetWindowPos.argtypes = [wt.HWND, wt.HWND, ctypes.c_int, ctypes.c_int,
                                ctypes.c_int, ctypes.c_int, wt.UINT]
user32.FindWindowW.restype = wt.HWND
user32.FindWindowW.argtypes = [wt.LPCWSTR, wt.LPCWSTR]
user32.GetForegroundWindow.restype = wt.HWND
user32.SetForegroundWindow.argtypes = [wt.HWND]
user32.MonitorFromPoint.restype = wt.HMONITOR
user32.MonitorFromPoint.argtypes = [wt.POINT, wt.DWORD]
user32.GetMonitorInfoW.argtypes = [wt.HMONITOR, ctypes.c_void_p]

# -- Windows 11 的尺寸和动画参数（96 DPI 下的像素）------------------------------
EDGE = 12               # 浮层到任务栏、屏幕边缘的距离
PAD = 16                # 设置等二级页的内边距
BAR = 64                # 右键小托盘的高度，也是弹出时正方形的边长
CELL = 80               # 每台设备的宽度，固定
NAME_W = 70             # 圆环下设备名的最大宽度，超出用“…”省略
RING, STROKE = 32, 3.5
ACTIONS = 44            # 右侧操作区宽度
MAX_CELLS = 6
RADIUS = 4              # 控件圆角
CORNER = 8              # 浮层圆角
MARGIN = 28             # 浮层四周留给阴影的空间

# 系统快速设置面板的阴影（实测拟合）：不透明度、模糊 σ、向下偏移
SHADOWS = ((0.33, 6.1, 9.1), (0.27, 2.05, 2.2))

POP_MS, MORPH_AT, MORPH_MS = 240, 140, 320
CELL_AT, CELL_GAP, CELL_MS, SWEEP_MS = 130, 60, 300, 650
HIDE_MS, FADE_MS = 150, 110


def _bezier(x1, y1, x2, y2) -> QEasingCurve:
    c = QEasingCurve(QEasingCurve.BezierSpline)
    c.addCubicBezierSegment(QPointF(x1, y1), QPointF(x2, y2), QPointF(1, 1))
    return c


DECELERATE = _bezier(0.1, 0.9, 0.2, 1.0)    # 系统浮层的进入曲线
STANDARD = _bezier(0.55, 0.0, 0.1, 1.0)     # 形变：缓起缓落
SOFT = _bezier(0.25, 0.6, 0.2, 1.0)         # 改名框展开：柔和减速
ACCELERATE = _bezier(0.7, 0.0, 1.0, 0.5)    # 退出曲线

G_MORE, G_BACK, G_EDIT, G_DELETE = "\uE712", "\uE72B", "\uE70F", "\uE74D"
G_REFRESH, G_BOLT, G_OK, G_CANCEL = "\uE72C", "\uE945", "\uE8FB", "\uE711"
G_DOWN, G_POWER = "\uE70D", "\uE7E8"
G_DEVICE, G_AUTO = "\uE88E", "\uE721"
G_KIND = {"mouse": "\uE962", "headset": "\uE7F6", "keyboard": "\uE92E",
          "gamepad": "\uE7FC", "other": G_DEVICE}
# 选图标页的选项；空串是自动识别
KIND_CHOICES = (("mouse", "鼠标"), ("keyboard", "键盘"), ("headset", "耳机"),
                ("gamepad", "手柄"), ("other", "其他"), ("", "自动识别"))

INTERVALS = [(30, "30 秒"), (60, "1 分钟"), (120, "2 分钟"), (300, "5 分钟"),
             (600, "10 分钟"), (1800, "30 分钟")]


class Theme:
    """Fluent 配色，随系统深浅色切换。"""

    def __init__(self):
        self.set(False)

    def set(self, light: bool):
        self.light = light

        def ink(a, dark_a=None):
            return (QColor(0, 0, 0, round(a * 255)) if light
                    else QColor(255, 255, 255, round((dark_a or a) * 255)))
        self.text = ink(0.894, 1.0)
        self.text2 = ink(0.605, 0.786)
        self.text3 = ink(0.446, 0.544)
        self.track = ink(0.10, 0.12)
        self.divider = ink(0.08, 0.0837)
        self.hover = ink(0.0373, 0.0605)
        self.press = ink(0.0241, 0.0419)
        self.border = ink(0.0578, 0.0698)
        self.card = QColor(255, 255, 255, 179 if light else 13)
        self.control = QColor(255, 255, 255, 179 if light else 15)
        self.strong = ink(0.446, 0.544)
        self.solid = QColor("#F9F9F9" if light else "#2C2C2C")
        self.critical = QColor("#C42B1C" if light else "#FF99A4")
        # 叠在亚克力上的底色，按系统面板的实际颜色校准
        self.tint = QColor(243, 243, 243, 200) if light else QColor(36, 36, 36, 240)
        self.edge = QColor(0, 0, 0, 15 if light else 51)    # 浮层外描边
        self.accent = QGuiApplication.palette().color(QPalette.Accent)
        self.on_accent = (QColor("#FFFFFF") if self.accent.lightnessF() < 0.5
                          else QColor("#000000"))


T = Theme()


def rgba(c: QColor) -> str:
    return f"rgba({c.red()},{c.green()},{c.blue()},{c.alpha()})"


def font(px: int, semibold: bool = False, display: bool = False) -> QFont:
    f = QFont(["Segoe UI Variable Display" if display else
               "Segoe UI Variable Text", "Segoe UI", "Microsoft YaHei UI"])
    f.setPixelSize(px)
    f.setWeight(QFont.DemiBold if semibold else QFont.Normal)
    return f


def icon_font(px: int) -> QFont:
    f = QFont(["Segoe Fluent Icons", "Segoe MDL2 Assets"])
    f.setPixelSize(px)
    return f


class Track:
    """一个随时间变化的数值。"""

    def __init__(self, a: float, b: float, start: float = 0, ms: float = 0,
                 curve: QEasingCurve = DECELERATE):
        self.a, self.b, self.start, self.ms, self.curve = a, b, start, ms, curve

    def at(self, now: float) -> float:
        return self.a + (self.b - self.a) * progress(
            now, self.start, self.ms, self.curve)

    def done(self, now: float) -> bool:
        return now >= self.start + self.ms


def progress(now: float, start: float, ms: float, curve=DECELERATE) -> float:
    if now >= start + ms:
        return 1.0
    return curve.valueForProgress((now - start) / ms) if now > start else 0.0


def now_ms() -> float:
    return time.perf_counter() * 1000


def dwm_set(hwnd: int, attr: int, value: int) -> bool:
    v = ctypes.c_int(value)
    return dwmapi.DwmSetWindowAttribute(wt.HWND(hwnd), attr, ctypes.byref(v), 4) == 0


# ===========================================================================
# 控件
# ===========================================================================
class Button(QAbstractButton):
    """Fluent 按钮：subtle（只在悬停时有底色）、standard、accent。"""

    def __init__(self, text: str = "", glyph: str = "", kind: str = "standard",
                 tip: str = "", click: Optional[Callable] = None, parent=None):
        super().__init__(parent)
        self.kind, self.glyph = kind, glyph
        self.glyph_size = 16
        self.setText(text)
        self.setAccessibleName(tip or text)
        if tip:
            self.setToolTip(tip)
        self.setFocusPolicy(Qt.TabFocus)
        if click:
            self.clicked.connect(click)

    def sizeHint(self) -> QSize:
        if not self.text():
            return QSize(32, 32)
        w = QFontMetricsF(font(14)).horizontalAdvance(self.text()) + 24
        return QSize(round(w + (20 if self.glyph else 0)), 32)

    minimumSizeHint = sizeHint

    def enterEvent(self, e):
        self.update()

    def leaveEvent(self, e):
        self.update()

    def paintEvent(self, e):
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        r = QRectF(self.rect()).adjusted(0.5, 0.5, -0.5, -0.5)
        down, hot = self.isDown(), self.underMouse()
        ink = T.text2 if down else T.text
        p.setPen(Qt.NoPen)
        if not self.isEnabled():
            ink = T.text3
        if self.kind == "accent" and self.isEnabled():
            c = QColor(T.accent)
            c.setAlphaF(0.8 if down else 0.9 if hot else 1.0)
            p.setBrush(c)
            ink = T.on_accent
        elif self.kind == "subtle":
            p.setBrush(T.press if down else T.hover if hot else Qt.NoBrush)
        else:
            p.setPen(QPen(T.border, 1))
            p.setBrush(T.press if down else T.hover if hot else T.control)
        p.drawRoundedRect(r, RADIUS, RADIUS)
        if self.hasFocus() and self.window().property("keyboard"):
            p.setBrush(Qt.NoBrush)
            p.setPen(QPen(T.text, 2))
            p.drawRoundedRect(r.adjusted(.5, .5, -.5, -.5), RADIUS, RADIUS)
        p.setPen(ink)
        box = QRectF(self.rect())
        if self.glyph and self.text():
            p.setFont(icon_font(10))
            p.drawText(box.adjusted(0, 0, -11, 0), Qt.AlignRight | Qt.AlignVCenter,
                       self.glyph)
            p.setFont(font(14))
            p.drawText(box.adjusted(11, 0, 0, 0), Qt.AlignLeft | Qt.AlignVCenter,
                       self.text())
        else:
            p.setFont(icon_font(self.glyph_size) if self.glyph else font(14))
            p.drawText(box, Qt.AlignCenter, self.glyph or self.text())


class Tile(QAbstractButton):
    """图标在上、文字在下的方块选项。"""

    def __init__(self, glyph: str, text: str, chosen: bool, click: Callable):
        super().__init__()
        self.glyph = glyph
        self.setText(text)
        self.setAccessibleName(text)
        self.setCheckable(True)
        self.setChecked(chosen)
        self.setFixedHeight(76)
        self.setFocusPolicy(Qt.TabFocus)
        self.clicked.connect(click)

    def enterEvent(self, e):
        self.update()

    def leaveEvent(self, e):
        self.update()

    def paintEvent(self, e):
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        on = self.isChecked()
        keyed = self.hasFocus() and self.window().property("keyboard")
        line = 2 if on or keyed else 1
        d = line / 2
        p.setPen(QPen(T.text if keyed else T.accent if on else T.border, line))
        p.setBrush(T.press if self.isDown() else T.hover if self.underMouse()
                   else T.control)
        p.drawRoundedRect(QRectF(self.rect()).adjusted(d, d, -d, -d), RADIUS, RADIUS)
        p.setPen(T.accent if on else T.text)
        p.setFont(icon_font(24))
        p.drawText(QRectF(0, 10, self.width(), 34), Qt.AlignCenter, self.glyph)
        p.setPen(T.text if on else T.text2)
        p.setFont(font(12))
        p.drawText(QRectF(0, 46, self.width(), 20), Qt.AlignCenter, self.text())


class Toggle(QAbstractButton):
    """Windows 11 开关：40×20，旋钮带 120ms 位移动画。"""

    def __init__(self, name: str, parent=None):
        super().__init__(parent)
        self.setCheckable(True)
        self.setAccessibleName(name)
        self.setFocusPolicy(Qt.TabFocus)
        self.setFixedSize(40, 20)
        self._x = Track(0, 0)
        self._timer = QTimer(self, interval=8, timeout=self._step)
        self.toggled.connect(self._go)

    def _go(self, on: bool):
        t = now_ms()
        self._x = Track(self._x.at(t), float(on), t, 160 if self.isVisible() else 0)
        self._timer.start()

    def _step(self):
        if self._x.done(now_ms()):
            self._timer.stop()
        self.update()

    def enterEvent(self, e):
        self.update()

    def leaveEvent(self, e):
        self.update()

    def paintEvent(self, e):
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        on, x = self.isChecked(), self._x.at(now_ms())
        r = QRectF(self.rect()).adjusted(.5, .5, -.5, -.5)
        p.setPen(Qt.NoPen if on else QPen(T.strong, 1))
        p.setBrush(T.accent if on else T.press)
        p.drawRoundedRect(r, r.height() / 2, r.height() / 2)
        d = 14 if self.underMouse() else 12
        p.setPen(Qt.NoPen)
        p.setBrush(T.on_accent if on else T.text2)
        p.drawEllipse(QPointF(10 + 20 * x, 10), d / 2, d / 2)


class Opacity:
    """给控件临时加透明度。"""

    def __init__(self, widget: QWidget, value: float):
        self.widget = widget
        self.effect = QGraphicsOpacityEffect(widget)
        self.effect.setOpacity(value)
        widget.setGraphicsEffect(self.effect)

    def set(self, v: float):
        self.effect.setOpacity(v)

    def fade_out(self, v: float):
        self.effect.setOpacity(1 - v)

    def clear(self):
        self.widget.setGraphicsEffect(None)


class Card(QWidget):
    """设置项的卡片底。"""

    def paintEvent(self, e):
        p = QPainter(self)
        p.setRenderHint(QPainter.Antialiasing)
        p.setPen(QPen(T.border, 1))
        p.setBrush(T.card)
        p.drawRoundedRect(QRectF(self.rect()).adjusted(.5, .5, -.5, -.5),
                          RADIUS, RADIUS)


def label(text: str, px: int = 14, role: str = "text", semibold: bool = False,
          wrap: bool = False) -> QLabel:
    w = QLabel(text)
    w.setFont(font(px, semibold))
    w.setWordWrap(wrap)
    w.setTextFormat(Qt.PlainText)
    w.setStyleSheet(f"color:{rgba(getattr(T, role))};background:transparent")
    return w


class Elided(QLabel):
    """放不下时用省略号，不撑宽布局。"""

    def minimumSizeHint(self):
        return QSize(20, super().minimumSizeHint().height())

    def paintEvent(self, e):
        p = QPainter(self)
        p.setFont(self.font())
        p.setPen(self.palette().color(QPalette.WindowText))
        fm = QFontMetricsF(self.font())
        p.drawText(QRectF(self.rect()), Qt.AlignLeft | Qt.AlignVCenter,
                   fm.elidedText(self.text(), Qt.ElideRight, self.width()))


def elided(text: str, px: int, color: QColor) -> Elided:
    w = Elided(text)
    w.setFont(font(px))
    pal = w.palette()
    pal.setColor(QPalette.WindowText, color)
    w.setPalette(pal)
    return w


def row(*items, margins=(16, 0, 12, 0), gap=8) -> QHBoxLayout:
    h = QHBoxLayout()
    h.setContentsMargins(*margins)
    h.setSpacing(gap)
    for i in items:
        if i is None:
            h.addStretch(1)
        elif isinstance(i, tuple):
            h.addWidget(i[0], i[1])
        else:
            h.addWidget(i)
    return h


# ===========================================================================
# 页面
# ===========================================================================
class Page(QWidget):
    pinned = False      # True 时点外面不自动关闭

    def __init__(self, fly: "Flyout"):
        super().__init__(fly.holder)
        self.fly, self.app = fly, fly.app

    def refresh(self):
        """数据或主题变了。"""

    def leave(self):
        """离开这一页。"""


class MainPage(Page):
    """设备圆环 ｜ 更多按钮。"""

    def __init__(self, fly):
        super().__init__(fly)
        self.setMouseTracking(True)
        self.t0 = -1e9              # 入场动画起点
        self.items: list[tuple[str, Reading]] = []
        self.levels: dict[str, Track] = {}
        self.scroll = Track(0, 0)
        self.more = Button(glyph=G_MORE, kind="subtle", tip="设置", parent=self,
                           click=lambda: fly.go(SettingsPage(fly)))
        self.more.setFixedSize(32, 32)
        self.fade = QGraphicsOpacityEffect(self.more)
        self.more.setGraphicsEffect(self.fade)
        self.refresh()

    def refresh(self):
        self.items = list(self.app.snapshot().items())
        t = now_ms()
        for key, r in self.items:
            target = float(r.level) if r.ok and r.level is not None else 0.0
            cur = self.levels.get(key)
            if cur is None:
                self.levels[key] = Track(target, target)
            elif cur.b != target:
                self.levels[key] = Track(cur.at(t), target, t, SWEEP_MS)
                self.fly.run()
        n = len(self.items)
        self.shown = min(n, MAX_CELLS)
        self.cells_w = self.shown * CELL if n else 176
        w = 12 + self.cells_w + ACTIONS
        self.setFixedSize(w, BAR)
        self.more.move(w - ACTIONS + (ACTIONS - 32) // 2, (BAR - 32) // 2)
        self.setAccessibleDescription("；".join(
            f"{r.name} {r.level}%" if r.ok else f"{r.name} {r.detail}"
            for _, r in self.items) or "没有设备")
        self.update()

    @staticmethod
    def _charging(r: Reading) -> bool:
        return r.ok and not r.stale and r.status == "charging"

    def enter(self, t: float):
        self.t0 = t
        self.scroll = Track(0, 0)

    def settled(self, t: float) -> bool:
        n = self.shown + 1
        return (t > self.t0 + CELL_AT + n * CELL_GAP + SWEEP_MS
                and self.scroll.done(t)
                and all(k.done(t) for k in self.levels.values()))

    def _cell_at(self, pos) -> int:
        x = pos.x() - 12
        if not (0 <= x < self.cells_w) or not self.items:
            return -1
        i = int((x + self.scroll.at(now_ms())) // CELL)
        return i if 0 <= i < len(self.items) else -1

    def paintEvent(self, e):
        p = QPainter(self)
        p.setRenderHints(QPainter.Antialiasing | QPainter.TextAntialiasing)
        t = now_ms()
        p.save()
        p.setClipRect(QRectF(12, 0, self.cells_w, BAR))
        off = self.scroll.at(t)
        if not self.items:
            a = progress(t, self.t0 + CELL_AT, CELL_MS)
            p.setOpacity(a)
            p.setPen(T.text2)
            p.setFont(font(12))
            p.drawText(QRectF(12, 0, self.cells_w - 12, BAR),
                       Qt.AlignLeft | Qt.AlignVCenter, "插入无线接收器来添加设备")
        for i, (key, r) in enumerate(self.items):
            x = 12 + i * CELL - off
            if -CELL < x < 12 + self.cells_w:
                self._cell(p, x, min(i, MAX_CELLS), key, r, t)
        p.restore()

        a = progress(t, self.t0 + CELL_AT + self.shown * CELL_GAP, CELL_MS)
        p.setOpacity(a)
        x = self.width() - ACTIONS - 0.5
        h = (BAR - 24) * a
        p.setPen(QPen(T.divider, 1))
        p.drawLine(QPointF(x, BAR / 2 - h / 2), QPointF(x, BAR / 2 + h / 2))
        if abs(self.fade.opacity() - a) > 0.001:
            self.fade.setOpacity(a)

    def _cell(self, p, x, order, key, r: Reading, t):
        at = self.t0 + CELL_AT + order * CELL_GAP
        a = progress(t, at, CELL_MS)
        if a <= 0:
            return
        live = r.ok and not r.stale
        p.save()
        p.setOpacity(a)
        p.translate(x, (1 - a) * 12)
        # 圆环包住设备图标
        ring = QRectF((CELL - RING + STROKE) / 2, 8 + STROKE / 2,
                      RING - STROKE, RING - STROKE)
        p.setBrush(Qt.NoBrush)
        p.setPen(QPen(T.track, STROKE))
        p.drawEllipse(ring)
        color = QColor(*level_color(r.level if r.ok else None, T.light))
        sweep = self.levels[key].at(t) * progress(t, at + 60, SWEEP_MS)
        if r.ok and sweep > 0:
            arc = QColor(color)
            arc.setAlphaF(1.0 if live else 0.5)
            pen = QPen(arc, STROKE)
            pen.setCapStyle(Qt.RoundCap)
            p.setPen(pen)
            p.drawArc(ring, 90 * 16, -round(sweep / 100 * 360 * 16))
        p.setFont(icon_font(14))
        p.setPen(T.text2 if live else T.text3)
        p.drawText(ring, Qt.AlignCenter, G_KIND.get(r.kind, G_DEVICE))

        # 圆环下面是小字号的设备名；正在充电时名字前加闪电，待学习的用强调色
        small = font(11)
        fm = QFontMetricsF(small)
        bolt = 12 if self._charging(r) else 0
        name = fm.elidedText(r.name, Qt.ElideRight, NAME_W - bolt)
        left = (CELL - fm.horizontalAdvance(name) - bolt) / 2
        line = QRectF(left, 8 + RING + 2, CELL, 16)
        if bolt:
            p.setFont(icon_font(10))
            p.setPen(color)
            p.drawText(line, Qt.AlignLeft | Qt.AlignVCenter, G_BOLT)
        p.setFont(small)
        p.setPen(T.accent if r.status == "unknown_proto" and r.present
                 else T.text if live else T.text3)
        p.drawText(line.translated(bolt, 0), Qt.AlignLeft | Qt.AlignVCenter, name)
        p.restore()

    def tip(self, r: Reading) -> str:
        if r.stale:
            return f"{r.name}\n{r.detail}"
        if r.ok:
            state = {"charging": "充电中", "full": "已充满"}.get(r.status, "")
            stamp = time.strftime("%H:%M", time.localtime(r.ts))
            return f"{r.name}\n{r.level}% · " + (f"{state} · " if state else "") + f"更新于 {stamp}"
        if r.status == "unknown_proto" and r.present:
            return f"{r.name}\n还不认识它的电量协议，点击开始学习"
        return f"{r.name}\n{r.detail}"

    def event(self, e):
        if e.type() == QEvent.ToolTip:
            i = self._cell_at(e.pos())
            if i >= 0:
                QToolTip.showText(e.globalPos(), self.tip(self.items[i][1]), self)
            else:
                QToolTip.hideText()
            return True
        return super().event(e)

    def _learnable(self, pos) -> Optional[Reading]:
        i = self._cell_at(pos)
        if i >= 0:
            r = self.items[i][1]
            if r.status == "unknown_proto" and r.present:
                return r
        return None

    def mouseMoveEvent(self, e):
        self.setCursor(Qt.PointingHandCursor if self._learnable(e.position())
                       else Qt.ArrowCursor)

    def mouseReleaseEvent(self, e):
        r = self._learnable(e.position())
        if r and e.button() == Qt.LeftButton:
            self.fly.go(CapturePage(self.fly, r))

    def wheelEvent(self, e):
        room = (len(self.items) - self.shown) * CELL
        if room > 0:
            t = now_ms()
            to = self.scroll.b + (CELL if e.angleDelta().y() < 0 else -CELL)
            self.scroll = Track(self.scroll.at(t), max(0, min(room, to)), t, 250)
            self.fly.run()


class SubPage(Page):
    """带返回按钮和标题的二级页。"""
    WIDTH = 360
    TITLE = ""

    def __init__(self, fly):
        super().__init__(fly)
        self.setFixedWidth(self.WIDTH)
        self.body = QVBoxLayout(self)
        self.body.setContentsMargins(PAD, 12, PAD, PAD)
        self.body.setSpacing(4)
        back = Button(glyph=G_BACK, kind="subtle", tip="返回",
                      click=self.back)
        self.body.addLayout(row(back, label(self.TITLE, 14, semibold=True), None,
                                margins=(0, 0, 0, 0)))
        self.body.addSpacing(8)

    def back(self):
        self.fly.go(MainPage(self.fly), back=True)


class DeviceRow(Card):
    """设置里的一台设备：可换图标、改名、删除、学习协议。

    切换时旧内容先淡出，新内容再出现；改名框从名字的位置慢慢展开。
    """

    def __init__(self, page: "SettingsPage", key: str, r: Reading):
        super().__init__()
        self.page, self.key, self.r = page, key, r
        self.setFixedHeight(56)
        self.view: Optional[QWidget] = None
        self.edit: Optional[QLineEdit] = None
        self.active = False         # 正在改名或确认删除
        self._swap(self._info(), animate=False)

    def resizeEvent(self, e):
        if self.view:
            self.view.setGeometry(self.rect())
        if self.edit:
            self.edit.setGeometry(self._edit_rect(1))

    def _view(self, *items, margins=(16, 0, 8, 0)) -> QWidget:
        w = QWidget(self)
        h = QHBoxLayout(w)
        h.setContentsMargins(*margins)
        h.setSpacing(4)
        for item, stretch in items:
            h.addWidget(item, stretch)
        return w

    def _swap(self, new: QWidget, animate: bool = True, step=None, done=None):
        old, self.view = self.view, new
        new.setGeometry(self.rect())
        if not animate:
            new.show()
            return
        old.setEnabled(False)
        fly = self.page.fly
        fade = Opacity(new, 0)
        new.show()

        def gone():
            old.hide()
            old.deleteLater()

        def finish():
            fade.clear()
            if done:
                done()
        fly.animate(0, 200, Opacity(old, 1).fade_out, gone, STANDARD, self)
        fly.animate(150, 260, fade.set, None, owner=self)
        fly.animate(150, 520 if step else 260, step or (lambda v: None), finish, SOFT, self)

    # -- 三种内容 ----------------------------------------------------------
    def _info(self) -> QWidget:
        r = self.r
        icon = Button(glyph=G_KIND.get(r.kind, G_DEVICE), kind="subtle", tip="更改图标",
                      click=lambda: self.page.fly.go(
                          KindPage(self.page.fly, self.key), in_turn=True))
        icon.glyph_size = 18
        icon.setFixedSize(36, 36)
        texts = QWidget()
        v = QVBoxLayout(texts)
        v.setContentsMargins(0, 8, 0, 8)
        v.setSpacing(0)
        v.addWidget(elided(r.name, 14, T.text))
        state = (r.detail.split(" · ")[0] if r.stale or not r.ok else
                 "充电中" if r.status == "charging" else r.source)
        v.addWidget(elided(f"{r.vid:04X}:{r.pid:04X} · {state}", 12, T.text2))
        items = [(icon, 0), (texts, 1)]
        if r.status == "unknown_proto" and r.present:
            items.append((Button("学习", click=lambda: self.page.fly.go(
                CapturePage(self.page.fly, r))), 0))
        items += [(Button(glyph=G_EDIT, kind="subtle", tip="改名", click=self.rename), 0),
                  (Button(glyph=G_DELETE, kind="subtle", tip="删除", click=self.ask), 0)]
        return self._view(*items, margins=(7, 0, 8, 0))

    def _edit_rect(self, v: float) -> QRect:
        """改名框的位置：v 从 0 到 1，由名字所在处展开到整行。"""
        x0, w0, x1, w1 = 46, 48, 12, self.width() - 12 - 84
        return QRect(round(x0 + (x1 - x0) * v), 12, round(w0 + (w1 - w0) * v), 32)

    def _activate(self):
        """同一时间只编辑一台设备：先取消其他行，再开始这一行。"""
        for other in self.page.findChildren(DeviceRow):
            if other is not self and other.active:
                other.normal()
        self.page.fly.settle(self)
        self.active = True
        self.page.editing.add(self.key)

    def rename(self):
        self._activate()
        view = self._view((QWidget(), 1),
                          (Button(glyph=G_OK, kind="subtle", tip="保存",
                                  click=self._save), 0),
                          (Button(glyph=G_CANCEL, kind="subtle", tip="取消",
                                  click=self.normal), 0))
        self.edit = edit = QLineEdit(self.r.name, view)
        edit.setMaxLength(40)
        edit.setFont(font(14))
        edit.setAccessibleName("设备名称")
        edit.setGeometry(self._edit_rect(0))
        edit.returnPressed.connect(self._save)
        self._swap(view, step=lambda v: edit.setGeometry(self._edit_rect(v)))
        edit.setFocus()
        # 全选且光标在开头：框还窄时也从第一个字开始显示
        edit.setSelection(len(self.r.name), -len(self.r.name))

    def _save(self):
        name = self.edit.text().strip()
        if name:
            self.r.name = name
        self.page.app.rename_device(self.key, name)
        self.normal()

    def normal(self):
        self.active = False
        edit, self.edit = self.edit, None
        if not edit:
            self.page.fly.settle(self)
        else:
            # 收起时改名框缩回名字的位置，同时淡出
            start = edit.geometry()
            edit.setCursorPosition(0)

            def shrink(v):
                end = self._edit_rect(0)
                edit.setGeometry(QRect(
                    round(start.x() + (end.x() - start.x()) * v), 12,
                    round(start.width() + (end.width() - start.width()) * v), 32))
            self.page.fly.settle(self)
            self.page.fly.animate(0, 200, shrink, None, STANDARD, self)
        self._swap(self._info(), done=lambda: self.page.edited(self.key))

    def ask(self):
        self._activate()

        def remove():
            self.page.editing.discard(self.key)
            self.page.app.remove_device(self.key)
        self._swap(self._view(
            (elided(f"删除 {self.r.name}？", 14, T.text), 1),
            (Button("删除", kind="accent", click=remove), 0),
            (Button("取消", click=self.normal), 0)))


class SettingsPage(SubPage):
    TITLE = "设置"

    def __init__(self, fly):
        super().__init__(fly)
        self.editing: set[str] = set()     # 正在改名或确认删除的设备
        self.stale = False                 # 编辑期间跳过了列表更新
        self.toggle = Toggle("开机自启")
        self.toggle.setChecked(be.startup_enabled())
        self.toggle.clicked.connect(self._startup)
        self.every = Button(glyph=G_DOWN, click=self._pick, tip="自动刷新间隔")
        self._name_interval()
        for text, w in (("开机自启", self.toggle), ("自动刷新", self.every)):
            card = Card()
            card.setFixedHeight(48)
            card.setLayout(row(label(text), None, w))
            self.body.addWidget(card)
        self.body.addSpacing(12)
        self.body.addWidget(label("设备", 14, semibold=True))
        self.body.addSpacing(4)
        self.area = QScrollArea()
        self.area.setWidgetResizable(True)
        self.area.setFrameShape(QScrollArea.NoFrame)
        self.area.setHorizontalScrollBarPolicy(Qt.ScrollBarAlwaysOff)
        self.area.viewport().setAutoFillBackground(False)
        self.body.addWidget(self.area)
        self.body.addSpacing(8)
        self.stamp = label("", 12, "text2")
        self.reload = Button(glyph=G_REFRESH, kind="subtle", tip="立即刷新",
                             click=self.app.refresh)
        self.body.addLayout(row(self.reload, self.stamp, None,
                                Button("退出", click=self.app.quit),
                                margins=(0, 0, 0, 0), gap=4))
        self.refresh()

    def edited(self, key: str):
        """一行编辑结束；补上编辑期间跳过的列表更新。"""
        self.editing.discard(key)
        if self.stale and not self.editing:
            QTimer.singleShot(0, self, self.refresh)

    def _name_interval(self):
        s = self.app.interval
        self.every.setText(dict(INTERVALS).get(s) or
                           (f"{s // 60} 分钟" if s % 60 == 0 else f"{s} 秒"))
        self.every.updateGeometry()

    def _pick(self):
        menu = QMenu(self)
        menu.setFont(font(14))
        for sec, text in INTERVALS:
            act = menu.addAction(text)
            act.setCheckable(True)
            act.setChecked(sec == self.app.interval)
            act.triggered.connect(lambda _=0, s=sec: (
                self.app.set_interval(s), self._name_interval()))
        dwm_set(int(menu.winId()), 33, 2)
        dwm_set(int(menu.winId()), 20, int(not T.light))
        menu.exec(self.every.mapToGlobal(self.every.rect().bottomLeft()))

    def _startup(self, on: bool):
        try:
            be.install_startup() if on else be.remove_startup()
        except Exception as e:
            self.stamp.setText(f"设置失败：{e}")
        self.toggle.setChecked(be.startup_enabled())

    def refresh(self):
        snap = self.app.snapshot()
        times = [r.ts for r in snap.values() if r.ok and not r.stale]
        self.stamp.setText("正在刷新…" if self.app.refreshing else
                           time.strftime("更新于 %H:%M:%S", time.localtime(max(times)))
                           if times else "没有设备应答")
        self.stale = bool(self.editing)
        if self.stale:
            return
        host = QWidget()
        v = QVBoxLayout(host)
        v.setContentsMargins(0, 0, 0, 0)
        v.setSpacing(4)
        for key, r in snap.items():
            v.addWidget(DeviceRow(self, key, r))
        if not snap:
            v.addWidget(label("插入无线接收器后，会询问是否添加", 12, "text2"))
        v.addStretch(1)
        self.area.setWidget(host)
        host.setAutoFillBackground(False)
        self.area.setFixedHeight(min(4, max(1, len(snap))) * 60 - 4)
        self.setFixedHeight(self.sizeHint().height())
        self.fly.fit()


class KindPage(SubPage):
    """给一台设备选图标。"""
    TITLE = "选择图标"

    def __init__(self, fly, key: str):
        super().__init__(fly)
        self.key = key
        self.body.addWidget(elided(self.app.snapshot()[key].name, 14, T.text))
        self.body.addWidget(label("选“自动识别”会按接收器的功能重新判断", 12, "text2"))
        self.body.addSpacing(8)
        now = self.app.chosen_kind(key)
        grid = QGridLayout()
        grid.setSpacing(8)
        for i, (kind, text) in enumerate(KIND_CHOICES):
            grid.addWidget(Tile(G_KIND.get(kind, G_AUTO), text, kind == now,
                                lambda _=0, k=kind: self._choose(k)), i // 3, i % 3)
        self.body.addLayout(grid)
        self.setFixedHeight(self.sizeHint().height())

    def _choose(self, kind: str):
        self.app.set_kind(self.key, kind)
        self.back()

    def back(self):
        self.fly.go(SettingsPage(self.fly), back=True, in_turn=True)

    def refresh(self):
        if self.key not in self.app.snapshot():
            self.back()


class AddPage(Page):
    """插入新设备时的询问。"""
    pinned = True

    def __init__(self, fly):
        super().__init__(fly)
        self.item = self.app.pending_adds[0]
        it = self.item
        self.setFixedWidth(320)
        v = QVBoxLayout(self)
        v.setContentsMargins(PAD, PAD, PAD, PAD)
        v.setSpacing(4)
        icon = QLabel(G_KIND.get(it["kind"], G_DEVICE))
        icon.setFont(icon_font(28))
        icon.setStyleSheet(f"color:{rgba(T.text)}")
        texts = QVBoxLayout()
        texts.setSpacing(0)
        texts.addWidget(label("发现新设备", 12, "text2"))
        texts.addWidget(elided(it["name"], 14, T.text))
        texts.addWidget(label(
            f"{it['vid']:04X}:{it['pid']:04X} · " +
            (f"电量 {it['level']}%" if it["level"] is not None else "暂时读不到电量"),
            12, "text2"))
        top = QHBoxLayout()
        top.setSpacing(16)
        top.addWidget(icon)
        top.addLayout(texts, 1)
        v.addLayout(top)
        v.addSpacing(12)
        yes = Button("添加", kind="accent", click=lambda: self._answer(True))
        no = Button("这次不加", click=lambda: self._answer(False))
        v.addLayout(row((yes, 1), (no, 1), margins=(0, 0, 0, 0)))
        self.setFixedHeight(self.sizeHint().height())

    def _answer(self, add: bool):
        it = self.item
        if it in self.app.pending_adds:
            self.app.pending_adds.remove(it)
        if add:
            self.app.add_device(it["vid"], it["pid"], it["name"])
        if self.app.pending_adds:
            self.fly.go(AddPage(self.fly))
        elif add:
            self.fly.go(MainPage(self.fly), back=True)
        else:
            self.fly.dismiss()

    def refresh(self):
        if self.item not in self.app.pending_adds:
            self._answer(False)     # 询问途中接收器被拔掉了


class CapturePage(SubPage):
    """抓包学习协议。"""
    TITLE = "学习电量协议"
    pinned = True

    def __init__(self, fly, r: Reading):
        super().__init__(fly)
        self.session = CaptureSession(r.vid, r.pid, fly.bridge.changed.emit)
        self.body.addWidget(label(r.name, 14, semibold=True))
        self.body.addWidget(label(
            "1. 彻底退出厂商软件，包括托盘图标\n"
            "2. 点“开始抓包”，允许管理员权限\n"
            "3. 打开厂商软件，等它显示电量\n4. 回到这里点“停止”，填入那个电量",
            12, "text2", wrap=True))
        self.body.addSpacing(8)
        card = Card()
        h = row(margins=(16, 10, 12, 10))
        self.status = label("", 12, "text", wrap=True)
        h.addWidget(self.status, 1)
        card.setLayout(h)
        card.setMinimumHeight(56)
        self.body.addWidget(card)
        self.body.addSpacing(8)
        self.level = QSpinBox()
        self.level.setRange(1, 100)
        self.level.setSuffix(" %")
        self.level.setFont(font(14))
        self.level.setFixedHeight(32)
        self.level.setButtonSymbols(QSpinBox.NoButtons)
        self.level.setAccessibleName("厂商软件显示的电量")
        self.level.lineEdit().returnPressed.connect(self._main)
        self.go = Button("开始抓包", kind="accent", click=self._main)
        self.pick = Button("选择 USBPcap", click=self._choose)
        self.site = Button("下载 USBPcap", click=lambda: webbrowser.open(
            "https://desowin.org/usbpcap/"))
        self.body.addLayout(row((self.level, 1), (self.go, 1), (self.pick, 1),
                                (self.site, 1), margins=(0, 0, 0, 0)))
        self.again = Button("重新抓包", click=self.session.start)
        self.export = Button("导出诊断", click=self._export,
                             tip="只含这台设备的请求和回复，不含移动和按键")
        self.body.addLayout(row((self.again, 1), (self.export, 1),
                                margins=(0, 0, 0, 0)))
        if not be.usbpcap_path():
            self.session.status = "抓包需要 USBPcap，这台电脑还没有找到它"
        self.timer = QTimer(self, interval=400, timeout=self.session.poll)
        self.timer.start()
        self._told = False
        self._was = ""
        self.refresh()

    def _main(self):
        s = self.session
        if s.state == "idle":
            if s.saved:
                self.fly.go(MainPage(self.fly), back=True)
            else:
                s.start()
        elif s.state == "running":
            s.stop()
        elif s.state == "level":
            s.submit(self.level.value())

    def _choose(self):
        path, _ = QFileDialog.getOpenFileName(
            None, "选择 USBPcapCMD.exe", "", "USBPcapCMD.exe (USBPcapCMD.exe)")
        if path:
            be.set_usbpcap_path(path)
            self.session.status = "准备好后点“开始抓包”"
            self.refresh()

    def _export(self):
        s = self.session
        path, _ = QFileDialog.getSaveFileName(
            None, "导出诊断", f"2.4G诊断_{s.vid:04X}_{s.pid:04X}.json", "JSON (*.json)")
        if path:
            try:
                with open(path, "w", encoding="utf-8") as f:
                    json.dump(s.report(), f, ensure_ascii=False, indent=1)
                s.status = "已导出，可以附在 GitHub 反馈里"
            except OSError as e:
                s.status = f"导出失败：{e}"
            self.refresh()

    def refresh(self):
        s = self.session
        self.again.setVisible(s.state == "level")
        self.export.setVisible(bool(s.failed) and s.state in ("idle", "level"))
        ready = bool(be.usbpcap_path())
        self.status.setText(s.status)
        self.level.setVisible(s.state == "level")
        self.go.setText({"running": "停止", "level": "确定", "busy": "请稍候"}.get(
            s.state, "完成" if s.saved else "开始抓包"))
        self.go.setVisible(ready)
        self.go.setEnabled(s.state != "busy")
        self.pick.setVisible(not ready)
        self.site.setVisible(not ready)
        if s.state == "level" and self._was != "level":
            self.level.setFocus()
            self.level.selectAll()
        self._was = s.state
        if s.saved and not self._told:
            self._told = True
            self.app.refresh()
        self.body.activate()
        self.setFixedHeight(max(self.body.heightForWidth(self.WIDTH),
                                self.body.sizeHint().height()))
        self.fly.fit()

    def leave(self):
        self.timer.stop()
        self.session.close()


# ===========================================================================
# 浮层
# ===========================================================================
class Bridge(QObject):
    """后台线程 → 界面线程。"""
    changed = Signal()
    show = Signal(object)
    quit = Signal()


class Flyout(QWidget):
    def __init__(self, app):
        super().__init__(None, Qt.Tool | Qt.FramelessWindowHint
                         | Qt.WindowStaysOnTopHint | Qt.NoDropShadowWindowHint)
        self.app = app
        self.bridge = Bridge()
        self.setWindowTitle("2.4G 外设电量")
        self.setAttribute(Qt.WA_TranslucentBackground)
        self.setAttribute(Qt.WA_QuitOnClose, False)
        self.hwnd = int(self.winId())
        self.glass = acrylic.create()
        self.panel = QRectF()           # 浮层在窗口里的范围，四周是阴影
        self._shadow: Optional[QImage] = None
        self._anims: list[list] = []
        self.holder = QWidget(self)     # 页面放在这里，形变时超出的部分被裁掉
        self.holder.move(MARGIN, MARGIN)
        self.page: Optional[Page] = None
        self.old: Optional[Page] = None
        self.state = "hidden"           # hidden / open / closing
        self.closed_at = 0.0
        self.x_ = self.w_ = self.h_ = self.b_ = Track(0, 0)
        self.fade_in = Track(1, 1)
        self._last = None
        self._clock = QTimer(self, interval=0, timeout=self._tick)
        self._clock.setTimerType(Qt.PreciseTimer)
        self._watch = QTimer(self, interval=300, timeout=self._watch_focus)
        self.bridge.changed.connect(self._changed)
        self.bridge.show.connect(self._show)
        # 用 exit 而不是 quit：后者会先询问窗口，被 closeEvent 拦下就退不掉
        self.bridge.quit.connect(lambda: QApplication.exit(0))
        # Qt 的强调色比系统消息晚一步更新，等它就绪后再取一次
        QGuiApplication.styleHints().colorSchemeChanged.connect(
            lambda _: QTimer.singleShot(0, self._recolor))
        self.restyle()

    # -- 系统外观 ----------------------------------------------------------
    def _use_acrylic(self) -> bool:
        return self.glass is not None and be.reg_dword(
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "EnableTransparency", 1) != 0

    def restyle(self):
        T.set(self.app.light)
        self.see_through = self._use_acrylic()
        QApplication.instance().setStyleSheet(f"""
            QScrollArea, QScrollArea > QWidget > QWidget {{ background: transparent }}
            QToolTip {{ color: {rgba(T.text)}; background: {T.solid.name()};
                        border: 1px solid {rgba(T.border)}; padding: 5px 8px }}
            QLineEdit, QSpinBox {{ color: {rgba(T.text)}; background: {rgba(T.control)};
                border: 1px solid {rgba(T.border)}; border-radius: 4px; padding: 0 8px;
                border-bottom: 2px solid {T.accent.name()};
                selection-background-color: {T.accent.name()};
                selection-color: {T.on_accent.name()} }}
            QMenu {{ color: {rgba(T.text)}; background: {T.solid.name()}; padding: 4px;
                     border: none }}
            QMenu::item {{ padding: 6px 28px 6px 12px; border-radius: 4px; margin: 1px }}
            QMenu::item:selected {{ background: {rgba(T.hover)} }}
            QMenu::item:checked {{ color: {T.accent.name()} }}
            QMenu::indicator {{ width: 0 }}
            QScrollBar:vertical {{ width: 6px; background: transparent }}
            QScrollBar::handle:vertical {{ background: {rgba(T.strong)};
                border-radius: 3px; min-height: 24px }}
            QScrollBar::add-line, QScrollBar::sub-line {{ height: 0 }}
        """)

    def _make_shadow(self) -> QImage:
        """按面板当前大小生成阴影。高斯阴影横竖可分离，用两个渐变相乘即可。"""
        S, r = self.S, self.panel
        img = QImage(self.size() * S, QImage.Format_ARGB32_Premultiplied)
        img.fill(Qt.transparent)
        out = QPainter(img)
        out.scale(S, S)
        area = QRectF(0, 0, img.width() / S, img.height() / S)

        def ramp(a: float, b: float, sigma: float, length: float, peak: float,
                 vertical: bool) -> QLinearGradient:
            g = QLinearGradient(0, 0, 0 if vertical else length, length if vertical else 0)
            reach = 3 * sigma
            marks = {0.0, length}
            for edge in (a, b):
                marks.update(edge - reach + reach * i / 8 for i in range(17))
            for m in sorted(m for m in marks if 0 <= m <= length):
                cover = (math.erf((m - a) / (sigma * 1.4142))
                         - math.erf((m - b) / (sigma * 1.4142))) / 2
                g.setColorAt(m / length, QColor.fromRgbF(0, 0, 0, max(0, cover) * peak))
            return g

        for alpha, sigma, drop in SHADOWS:
            # 阴影很柔和，按 1 倍分辨率生成再平滑放大，形变时更省时间
            layer = QImage(math.ceil(area.width()), math.ceil(area.height()),
                           QImage.Format_ARGB32_Premultiplied)
            layer.fill(Qt.transparent)
            p = QPainter(layer)
            p.fillRect(area, ramp(r.top() + drop, r.bottom() + drop, sigma,
                                  area.height(), alpha, True))
            p.setCompositionMode(QPainter.CompositionMode_DestinationIn)
            p.fillRect(area, ramp(r.left(), r.right(), sigma, area.width(), 1, False))
            p.end()
            out.setRenderHint(QPainter.SmoothPixmapTransform)
            out.drawImage(QRectF(layer.rect()), layer)
        # 描边是面板外面的一圈；面板范围内挖空，亚克力才不会被阴影染黑
        line = max(1, round(S)) / S
        out.setRenderHint(QPainter.Antialiasing)
        ring = QPainterPath()
        ring.addRoundedRect(r.adjusted(-line, -line, line, line),
                            CORNER + line, CORNER + line)
        out.fillPath(ring, T.edge)
        out.setCompositionMode(QPainter.CompositionMode_DestinationOut)
        out.setPen(Qt.NoPen)
        out.setBrush(Qt.black)
        out.drawRoundedRect(r, CORNER, CORNER)
        out.end()
        return img

    def paintEvent(self, e):
        if self.panel.isEmpty():
            return
        key = (self.panel.width(), self.panel.height(), self.S, T.light)
        if self._shadow is None or self._shadow_key != key:
            self._shadow, self._shadow_key = self._make_shadow(), key
        p = QPainter(self)
        p.setCompositionMode(QPainter.CompositionMode_Source)
        p.drawImage(QRectF(0, 0, self._shadow.width() / self.S,
                           self._shadow.height() / self.S), self._shadow)
        p.setCompositionMode(QPainter.CompositionMode_SourceOver)
        p.setRenderHint(QPainter.Antialiasing)
        p.setPen(Qt.NoPen)
        p.setBrush(T.tint if self.see_through else T.solid)
        p.drawRoundedRect(self.panel, CORNER, CORNER)

    def mousePressEvent(self, e):
        # 点在阴影上等于点在浮层外面
        if not self.panel.contains(e.position()) and not self.page.pinned:
            self.dismiss()

    # -- 位置 --------------------------------------------------------------
    def _locate(self, key: Optional[str]):
        """找到托盘图标和它所在屏幕的工作区（物理像素）。"""
        rect = self.app.tray.icon_rect(key or "") if self.app.tray else None
        if rect is None and self.app.tray and self.app.tray.keys:
            rect = self.app.tray.icon_rect(next(iter(self.app.tray.keys.values())))
        if rect:
            pt = wt.POINT((rect[0] + rect[2]) // 2, (rect[1] + rect[3]) // 2)
        else:
            pt = wt.POINT()
            user32.GetCursorPos(ctypes.byref(pt))

        class MONITORINFO(ctypes.Structure):
            _fields_ = [("cbSize", wt.DWORD), ("rcMonitor", wt.RECT),
                        ("rcWork", wt.RECT), ("dwFlags", wt.DWORD)]
        mi = MONITORINFO(ctypes.sizeof(MONITORINFO))
        mon = user32.MonitorFromPoint(pt, 2)
        user32.GetMonitorInfoW(mon, ctypes.byref(mi))
        dpi = wt.UINT(96)
        ctypes.windll.shcore.GetDpiForMonitor(wt.HMONITOR(mon), 0, ctypes.byref(dpi),
                                              ctypes.byref(wt.UINT()))
        self.S = dpi.value / 96
        self.cx = pt.x
        self.work = mi.rcWork
        self.on_top = mi.rcWork.top > mi.rcMonitor.top      # 任务栏在屏幕上方
        self.bar = user32.FindWindowW("Shell_TrayWnd", None)

    def _span(self, w: float) -> float:
        """宽 w 的浮层左边界：以图标为中心，不超出屏幕边距。"""
        m = EDGE * self.S
        return max(self.work.left + m,
                   min(self.work.right - m - w, self.cx - w / 2))

    def _rest(self) -> float:
        m = EDGE * self.S
        return self.work.top + m if self.on_top else self.work.bottom - m

    def _hidden(self, h: float) -> float:
        """整个藏到任务栏后面时，贴边一侧的坐标。"""
        return self.work.top - h if self.on_top else self.work.bottom + h

    # -- 打开、换页、关闭 --------------------------------------------------
    def _show(self, key: Optional[str]):
        if self.app.pending_adds:
            if self.state == "open":
                if not isinstance(self.page, (AddPage, CapturePage)):
                    self.go(AddPage(self))
            else:
                self.open(AddPage(self), key, activate=False)
            return
        if self.state == "open":
            if not self.page.pinned:
                self.dismiss()
            return
        if time.monotonic() - self.closed_at < 0.35:
            return      # 这次点击刚把浮层关掉，不要又弹出来
        self.open(MainPage(self), key)

    def open(self, page: Page, key: Optional[str] = None, activate: bool = True):
        self._locate(key)
        self._drop_old()
        self._set_page(page)
        S, t = self.S, now_ms()
        sq = BAR * S
        w, h = page.width() * S, page.height() * S
        # 第一段：正方形从任务栏后面升起；第二段：以图标为中心展开成长方形
        self.b_ = Track(self._hidden(sq), self._rest(), t, POP_MS)
        self.x_ = Track(self._span(sq), self._span(w), t + MORPH_AT, MORPH_MS, STANDARD)
        self.w_ = Track(sq, w, t + MORPH_AT, MORPH_MS, STANDARD)
        self.h_ = Track(sq, h, t + MORPH_AT, MORPH_MS, STANDARD)
        if isinstance(page, MainPage):
            self.fade_in = Track(1, 1)
            page.enter(t)
        else:
            self.fade_in = Track(0, 1, t + MORPH_AT, 200)
        self._opacity(page, self.fade_in.at(t))
        self.state, self._last = "open", None
        dwm_set(self.hwnd, 13, 1)       # 先隐身，摆好位置再露面，避免闪一帧
        self.see_through = self._use_acrylic()
        self._place(t)
        self.setAttribute(Qt.WA_ShowWithoutActivating, not activate)
        self.show()
        self._last = None
        self._place(t)
        self.repaint()
        dwm_set(self.hwnd, 13, 0)
        if self.see_through:
            self.glass.show(True)
        if activate:
            user32.SetForegroundWindow(self.hwnd)
        self._fg = user32.GetForegroundWindow()
        self._opened = time.monotonic()
        self._watch.start()
        self.run()
        self.app.refresh()

    def _set_page(self, page: Page):
        self.page = page
        page.move(0, 0)
        page.show()
        page.raise_()

    def _drop_old(self):
        for p in (self.old, self.page):
            if p is not None:
                p.leave()
                p.hide()
                p.deleteLater()
        self.old = self.page = None

    def go(self, page: Page, back: bool = False, in_turn: bool = False):
        """换页：同一个窗口连续形变，旧内容淡出、新内容淡入。

        in_turn 为真时先完全淡出，再淡入；否则两段略有重叠。
        """
        if self.state != "open":
            page.deleteLater()
            return
        t = now_ms()
        if self.old is not None:
            self.old.hide()
            self.old.deleteLater()
        self.old = self.page
        self.old.leave()
        self.old.setEnabled(False)
        out = 180 if in_turn else FADE_MS
        self.fade_out = Track(1, 0, t, out)
        self._set_page(page)
        if isinstance(page, MainPage):
            page.enter(t - CELL_AT + 40)
        self.fade_in = (Track(0, 1, t + out, 260) if in_turn
                        else Track(0, 1, t + 70, 180))
        self._opacity(page, 0)
        self._morph(t)
        page.setFocus()
        self.run()

    def fit(self):
        """当前页内容变高或变宽后，窗口跟着变。"""
        if self.state == "open":
            self._morph(now_ms())
            self.run()

    def _morph(self, t: float):
        w, h = self.page.width() * self.S, self.page.height() * self.S
        x = self._span(w)
        for name, to in (("x_", x), ("w_", w), ("h_", h)):
            tr = getattr(self, name)
            if tr.b != to:
                setattr(self, name, Track(tr.at(t), to, t, MORPH_MS, STANDARD))

    def dismiss(self):
        if self.state != "open":
            return
        t = now_ms()
        self.state = "closing"
        self.closed_at = time.monotonic()
        self._watch.stop()
        QToolTip.hideText()
        self.b_ = Track(self.b_.at(t), self._hidden(self.h_.at(t)), t,
                        HIDE_MS, ACCELERATE)
        self.run()

    # -- 逐帧 --------------------------------------------------------------
    def run(self):
        if self.state != "hidden" and not self._clock.isActive():
            self._clock.start()

    def animate(self, delay: float, ms: float, step: Callable,
                done: Optional[Callable] = None, curve: QEasingCurve = DECELERATE,
                owner: object = None):
        """控件动画：每帧用 0→1 调 step，结束调 done；与窗口动画同一个时钟。"""
        self._anims.append([now_ms() + delay, ms, curve, step, done, owner])
        self.run()

    def settle(self, owner: object):
        """把 owner 还没播完的动画立即跳到结尾，用户连续操作时不用等。"""
        for a in [a for a in self._anims if a[5] is owner]:
            a[0] = -1e9
        self._run_anims(now_ms(), owner)

    def _run_anims(self, t: float, only: object = None):
        for a in list(self._anims):
            start, ms, curve, step, done, owner = a
            if t < start or (only is not None and owner is not only):
                continue
            try:
                step(progress(t, start, ms, curve))
                if t >= start + ms:
                    self._anims.remove(a)
                    if done:
                        done()
            except RuntimeError:        # 控件所在的页已经关掉
                if a in self._anims:
                    self._anims.remove(a)

    def _opacity(self, page: Page, v: float):
        eff = page.graphicsEffect()
        if v >= 1:
            if eff:
                page.setGraphicsEffect(None)
            return
        if eff is None:
            eff = QGraphicsOpacityEffect(page)
            page.setGraphicsEffect(eff)
        eff.setOpacity(v)

    def _place(self, t: float):
        x, w, h, b = (tr.at(t) for tr in (self.x_, self.w_, self.h_, self.b_))
        left, right = round(x), round(x + w)
        top = round(b) if self.on_top else round(b) - round(h)
        rect = (left, top, right - left, round(h))
        if rect != self._last:
            self._last = rect
            S = self.S
            m = round(MARGIN * S)
            self.panel = QRectF(m / S, m / S, rect[2] / S, rect[3] / S)
            self.holder.move(round(m / S), round(m / S))
            self.holder.resize(math.ceil(rect[2] / S), math.ceil(rect[3] / S))
            # 排在任务栏后面：浮层看起来是从任务栏里升起来的
            user32.SetWindowPos(self.hwnd, self.bar, left - m, top - m,
                                rect[2] + 2 * m, rect[3] + 2 * m, 0x0010 | 0x0200)
            if self.see_through:
                self.glass.place(*rect, CORNER * S, self.hwnd)
            if self.isVisible():
                self.repaint()

    def _tick(self):
        t = now_ms()
        if self.old is not None:
            self._opacity(self.old, self.fade_out.at(t))
            if self.fade_out.done(t):
                self.old.hide()
                self.old.deleteLater()
                self.old = None
        if self.page is not None:
            self._opacity(self.page, self.fade_in.at(t))
            if isinstance(self.page, MainPage):
                self.page.update()
        self._run_anims(t)
        self._place(t)      # 放在最后：移动和内容变化合成一次重绘
        moving = not all(tr.done(t) for tr in (self.x_, self.w_, self.h_, self.b_))
        if not moving and self.state == "closing":
            self._clock.stop()
            self.state = "hidden"
            self.hide()
            if self.glass:
                self.glass.show(False)
            self._anims.clear()
            self._drop_old()
            if self.app.panel_only:
                self.app.quit()
            return
        busy = (moving or self._anims or self.old is not None or not self.fade_in.done(t)
                or (isinstance(self.page, MainPage) and not self.page.settled(t)))
        if not busy:
            self._clock.stop()
            return
        dwmapi.DwmFlush()       # 等下一次合成，动画与屏幕刷新率同步

    # -- 事件 --------------------------------------------------------------
    def _changed(self):
        if T.light != self.app.light:
            self._recolor()
        if self.page is not None and self.state == "open":
            self.page.refresh()
            self.fit()
            self.update()

    def _recolor(self):
        self.restyle()
        if self.state == "open" and isinstance(self.page, SettingsPage):
            self.go(SettingsPage(self))
        elif self.state == "open" and isinstance(self.page, KindPage):
            self.go(KindPage(self, self.page.key))
        self.update()

    def _watch_focus(self):
        """点到浮层外面就关闭；系统没给焦点时也能正确关闭。"""
        if self.page is None or self.page.pinned or QApplication.activePopupWidget():
            return
        fg = user32.GetForegroundWindow()
        if fg == self.hwnd or (self._fg != self.hwnd
                               and time.monotonic() - self._opened < 0.6):
            self._fg = fg       # 刚打开时焦点还在切换，以稳定后的为准
        elif fg != self._fg:
            self.dismiss()

    def changeEvent(self, e):
        if (e.type() == QEvent.ActivationChange and self.state == "open"
                and not self.isActiveWindow()):
            QTimer.singleShot(0, self._watch_focus)
        super().changeEvent(e)

    def keyPressEvent(self, e):
        if e.key() == Qt.Key_Escape:
            if isinstance(self.page, SubPage):
                self.page.back()
            else:
                self.dismiss()
        else:
            super().keyPressEvent(e)

    def event(self, e):
        if e.type() in (QEvent.KeyPress, QEvent.ShortcutOverride):
            if e.key() == Qt.Key_Tab:
                self.setProperty("keyboard", True)
        return super().event(e)

    def closeEvent(self, e):
        e.ignore()
        self.dismiss()


def run_ui(app):
    QGuiApplication.setHighDpiScaleFactorRoundingPolicy(
        Qt.HighDpiScaleFactorRoundingPolicy.PassThrough)
    qt = QApplication.instance() or QApplication(["2.4G"])
    qt.setQuitOnLastWindowClosed(False)
    fly = Flyout(app)
    # 首次绘制要加载字体，约 0.3 秒；提前离屏画一遍，打开时就不会卡顿
    warm = MainPage(fly)
    warm.grab()
    warm.hide()
    warm.deleteLater()
    app.on_change = fly.bridge.changed.emit
    app.on_show = fly.bridge.show.emit
    app.on_quit = fly.bridge.quit.emit
    if app.stopping:
        return
    if app.show_key is not None:
        QTimer.singleShot(0, lambda: fly._show(app.show_key))
    qt.exec()
