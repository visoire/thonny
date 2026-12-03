# SPDX-License-Identifier: MIT OR Apache-2.0
"""Turtle graphics for a Python without a window, imported by programs as ``turtle``.

It offers the names of the standard ``turtle`` module that school programs use, and was written for
this project. It does not draw by itself: it sends drawing steps to the IDE (``Draw`` in
``thonny-protocol``). Keys, mouse clicks and timers are not supported, and calling them says so.
"""

import math
import sys
import time
import types

MAX_SHAPES = 20_000
_BATCH = 500
# Seconds to wait after a move, by speed 0 to 10. 0 is "as fast as possible".
_DELAYS = (0.0, 0.2, 0.12, 0.08, 0.05, 0.035, 0.02, 0.012, 0.008, 0.004, 0.002)
_SPEEDS = {"fastest": 0, "fast": 10, "normal": 6, "slow": 3, "slowest": 1}
_SHAPES = ("arrow", "classic", "turtle", "circle", "square", "triangle")
_UNSUPPORTED = (
    "bgpic", "getcanvas", "listen", "onclick", "ondrag", "onkey", "onkeypress", "onkeyrelease",
    "onrelease", "onscreenclick", "ontimer", "register_shape", "addshape", "undo",
)

_COLOR_NAMES = frozenset("""
aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue blueviolet
brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson cyan darkblue
darkcyan darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta darkolivegreen darkorange
darkorchid darkred darksalmon darkseagreen darkslateblue darkslategray darkslategrey darkturquoise
darkviolet deeppink deepskyblue dimgray dimgrey dodgerblue firebrick floralwhite forestgreen
fuchsia gainsboro ghostwhite gold goldenrod gray green greenyellow grey honeydew hotpink indianred
indigo ivory khaki lavender lavenderblush lawngreen lemonchiffon lightblue lightcoral lightcyan
lightgoldenrodyellow lightgray lightgreen lightgrey lightpink lightsalmon lightseagreen
lightskyblue lightslategray lightslategrey lightsteelblue lightyellow lime limegreen linen magenta
maroon mediumaquamarine mediumblue mediumorchid mediumpurple mediumseagreen mediumslateblue
mediumspringgreen mediumturquoise mediumvioletred midnightblue mintcream mistyrose moccasin
navajowhite navy oldlace olive olivedrab orange orangered orchid palegoldenrod palegreen
paleturquoise palevioletred papayawhip peachpuff peru pink plum powderblue purple rebeccapurple
red rosybrown royalblue saddlebrown salmon sandybrown seagreen seashell sienna silver skyblue
slateblue slategray slategrey snow springgreen steelblue tan teal thistle tomato turquoise violet
wheat white whitesmoke yellow yellowgreen
""".split())


class TurtleGraphicsError(Exception):
    pass


class Terminator(Exception):
    pass


class Vec2D(tuple):
    """A position or direction, as ``position()`` returns it."""

    def __new__(cls, x, y):
        return tuple.__new__(cls, (x, y))

    def __add__(self, other):
        return Vec2D(self[0] + other[0], self[1] + other[1])

    def __sub__(self, other):
        return Vec2D(self[0] - other[0], self[1] - other[1])

    def __mul__(self, other):
        if isinstance(other, Vec2D):
            return self[0] * other[0] + self[1] * other[1]
        return Vec2D(self[0] * other, self[1] * other)

    __rmul__ = __mul__

    def __neg__(self):
        return Vec2D(-self[0], -self[1])

    def __abs__(self):
        return math.hypot(*self)

    def __getnewargs__(self):
        return (self[0], self[1])

    def __repr__(self):
        return "(%.2f,%.2f)" % self


# Set by connect(): hands a list of drawing steps to the IDE.
_send = None
_sleep = time.sleep


def connect(send, sleep=time.sleep):
    global _send, _sleep
    _send, _sleep = send, sleep
    new_screen()


def new_screen():
    """Forgets everything, as closing the turtle window would. The IDE clears its own panel."""
    global _screen
    _screen = _ScreenState()


def flush():
    """Sends what is still waiting, for example with animation off."""
    _screen.flush()


def _number(value):
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        value = float(value)
    value = float(value)
    if not math.isfinite(value):
        raise TurtleGraphicsError(f"not a usable number: {value}")
    return value


class _ScreenState:
    def __init__(self):
        self.turtles = []
        self.pending = []
        self.animate = True
        self.background = "white"
        self.color_scale = 1.0
        self.logo = False
        self.shapes = {}  # turtle id -> number of shapes kept
        self.full = False
        self.next_turtle = 0
        self.next_fill = 0

    def emit(self, *ops):
        self.pending.extend(ops)
        if self.animate or len(self.pending) >= _BATCH:
            self.flush()

    def flush(self):
        if self.pending and _send is not None:
            ops, self.pending = self.pending, []
            _send(ops)

    def add(self, turtle, op):
        """A shape that stays on the screen, up to a limit that keeps the page usable."""
        if sum(self.shapes.values()) >= MAX_SHAPES:
            if not self.full:
                self.full = True
                sys.stderr.write(f"turtle: the drawing is full ({MAX_SHAPES} shapes); more is not shown.\n")
            return
        self.shapes[turtle] = self.shapes.get(turtle, 0) + 1
        self.emit(op)

    def clear(self, turtle):
        self.shapes.pop(turtle, None)
        self.full = False
        self.emit({"op": "clear", "turtle": turtle})

    def color(self, value):
        """``(css, as_given)`` for a colour argument."""
        if isinstance(value, str):
            text = value.strip()
            if text.startswith("#"):
                digits = text[1:]
                if len(digits) in (3, 6) and all(c in "0123456789abcdefABCDEF" for c in digits):
                    return text, value
            else:
                name = text.replace(" ", "").lower()
                if name in _COLOR_NAMES:
                    return name, value
            raise TurtleGraphicsError(f"bad color string: {value}")
        try:
            red, green, blue = value
            parts = [_number(part) for part in (red, green, blue)]
        except (TypeError, ValueError):
            raise TurtleGraphicsError(f"bad color arguments: {value!r}") from None
        if not all(0 <= part <= self.color_scale for part in parts):
            raise TurtleGraphicsError(f"bad color sequence: {value!r}")
        css = "#%02x%02x%02x" % tuple(round(255 * part / self.color_scale) for part in parts)
        return css, tuple(value)


_screen = _ScreenState()

# Tracebacks name the errors as the standard module does.
TurtleGraphicsError.__module__ = Terminator.__module__ = "turtle"


class RawTurtle:
    def __init__(self, canvas=None, shape="classic", undobuffersize=None, visible=True):
        if _send is None:
            raise TurtleGraphicsError("turtle graphics are not available here")
        self._screen = _screen
        self._id = self._screen.next_turtle
        self._screen.next_turtle += 1
        self._screen.turtles.append(self)
        self._initial_shape = shape
        self._initial_visible = visible
        self._full_circle = 360.0
        self._defaults()
        self._moved()

    def _defaults(self):
        self._x = self._y = 0.0
        self._angle = 90.0 if self._screen.logo else 0.0
        self._down = True
        self._width = 1
        self._color = ("black", "black")
        self._fill = ("black", "black")
        self._shape = self._initial_shape
        self._size = 1.0
        self._visible = self._initial_visible
        self._speed = 3
        self._wait_scale = 1.0  # shorter waits for the many pieces of a circle
        self._filling = None  # (id, points) between begin_fill and end_fill

    # -- sending -------------------------------------------------------------

    def _look(self):
        return {
            "at": [self._x, self._y],
            "heading": self._angle % 360.0,
            "color": self._color[0],
            "fill": self._fill[0],
            "shape": self._shape,
            "size": self._size,
        }

    def _moved(self, wait=False):
        self._screen.emit({"op": "turtle", "turtle": self._id, "look": self._look(), "visible": self._visible})
        if wait and self._screen.animate and _DELAYS[self._speed]:
            _sleep(_DELAYS[self._speed] * self._wait_scale)

    def _to(self, x, y, draw=True):
        x, y = _number(x), _number(y)
        start = [self._x, self._y]
        self._x, self._y = x, y
        if draw and self._down and start != [x, y]:
            self._screen.add(self._id, {
                "op": "line", "turtle": self._id, "from": start, "to": [x, y],
                "color": self._color[0], "width": self._width,
            })
        if self._filling:
            self._filling[1].append([x, y])
        self._moved(wait=True)

    # -- angles ----------------------------------------------------------------

    def _degrees(self, angle):
        return _number(angle) * 360.0 / self._full_circle

    def degrees(self, fullcircle=360.0):
        self._full_circle = _number(fullcircle)

    def radians(self):
        self.degrees(2 * math.pi)

    def _from_math(self, angle):
        """An angle counterclockwise from east, as the user counts it."""
        user = (90.0 - angle) if self._screen.logo else angle
        return (user % 360.0) * self._full_circle / 360.0

    # -- motion ----------------------------------------------------------------

    def forward(self, distance):
        distance = _number(distance)
        radians = math.radians(self._angle)
        self._to(self._x + distance * math.cos(radians), self._y + distance * math.sin(radians))

    def backward(self, distance):
        self.forward(-_number(distance))

    def left(self, angle):
        self._angle = (self._angle + self._degrees(angle)) % 360.0
        self._moved()

    def right(self, angle):
        self.left(-_number(angle))

    def goto(self, x, y=None):
        if y is None:
            x, y = x
        self._to(x, y)

    def teleport(self, x=None, y=None, *, fill_gap=False):
        self._to(self._x if x is None else x, self._y if y is None else y, draw=False)

    def setx(self, x):
        self._to(x, self._y)

    def sety(self, y):
        self._to(self._x, y)

    def setheading(self, to_angle):
        angle = self._degrees(to_angle)
        self._angle = ((90.0 - angle) if self._screen.logo else angle) % 360.0
        self._moved()

    def home(self):
        self._to(0.0, 0.0)
        self.setheading(0)

    def circle(self, radius, extent=None, steps=None):
        """An arc as short straight pieces, with the centre ``radius`` units to the left."""
        radius = _number(radius)
        extent = 360.0 if extent is None else self._degrees(extent)
        if steps is None:
            steps = 1 + int(min(11 + abs(radius) / 6.0, 59.0) * abs(extent) / 360.0)
        steps = int(steps)
        if steps < 1:
            raise TurtleGraphicsError("circle() needs at least one step")
        turn = extent / steps
        length = 2.0 * radius * math.sin(math.radians(turn / 2))
        if radius < 0:
            length, turn = -length, -turn
        # Half a turn before and after puts the corners of the pieces on the circle.
        self._angle += turn / 2
        self._wait_scale = min(1.0, 8 / steps)
        try:
            for _ in range(steps):
                self.forward(length)
                self._angle += turn
        finally:
            self._wait_scale = 1.0
        self._angle = (self._angle - turn / 2) % 360.0
        self._moved()

    def dot(self, size=None, *color):
        if size is not None and not isinstance(size, (int, float)):
            size, color = None, (size, *color)
        if size is None:
            size = max(self._width + 4, 2 * self._width)
        if not color:
            css = self._color[0]
        else:
            css = self._screen.color(color[0] if len(color) == 1 else color)[0]
        self._screen.add(self._id, {
            "op": "dot", "turtle": self._id, "at": [self._x, self._y], "size": _number(size), "color": css,
        })
        self._moved()

    def stamp(self):
        self._screen.add(self._id, {"op": "stamp", "turtle": self._id, "look": self._look()})
        return self._screen.shapes.get(self._id, 0)

    def speed(self, speed=None):
        if speed is None:
            return self._speed
        if isinstance(speed, str):
            if speed not in _SPEEDS:
                raise TurtleGraphicsError(f"bad speed: {speed}")
            speed = _SPEEDS[speed]
        # As in the standard module, anything outside the range means "fastest".
        self._speed = int(round(speed)) if 0.5 < speed < 10.5 else 0

    # -- where it is -------------------------------------------------------------

    def position(self):
        return Vec2D(self._x, self._y)

    def xcor(self):
        return self._x

    def ycor(self):
        return self._y

    def heading(self):
        return self._from_math(self._angle)

    def _point(self, x, y):
        if y is None:
            if isinstance(x, RawTurtle):
                return x._x, x._y
            x, y = x
        return _number(x), _number(y)

    def towards(self, x, y=None):
        x, y = self._point(x, y)
        return self._from_math(math.degrees(math.atan2(y - self._y, x - self._x)))

    def distance(self, x, y=None):
        x, y = self._point(x, y)
        return math.hypot(x - self._x, y - self._y)

    # -- pen ---------------------------------------------------------------------

    def pendown(self):
        self._down = True

    def penup(self):
        self._down = False

    def isdown(self):
        return self._down

    def pensize(self, width=None):
        if width is None:
            return self._width
        self._width = max(_number(width), 0.0)
        if self._width.is_integer():
            self._width = int(self._width)

    def _color_argument(self, args):
        return self._screen.color(args[0] if len(args) == 1 else args)

    def pencolor(self, *args):
        if not args:
            return self._color[1]
        self._color = self._color_argument(args)
        self._moved()

    def fillcolor(self, *args):
        if not args:
            return self._fill[1]
        self._fill = self._color_argument(args)
        self._moved()

    def color(self, *args):
        if not args:
            return self._color[1], self._fill[1]
        if len(args) == 2:
            pen, fill = self._screen.color(args[0]), self._screen.color(args[1])
        else:
            pen = fill = self._color_argument(args)
        self._color, self._fill = pen, fill
        self._moved()

    def filling(self):
        return self._filling is not None

    def begin_fill(self):
        self._screen.next_fill += 1
        self._filling = (self._screen.next_fill, [[self._x, self._y]])
        self._screen.add(self._id, {"op": "fill_start", "turtle": self._id, "id": self._screen.next_fill})

    def end_fill(self):
        if self._filling is None:
            return
        number, points = self._filling
        self._filling = None
        if len(points) > 2:
            self._screen.emit({
                "op": "fill", "turtle": self._id, "id": number, "points": points, "color": self._fill[0],
            })

    def write(self, arg, move=False, align="left", font=("Arial", 8, "normal")):
        align = str(align).lower()
        if align not in ("left", "center", "right"):
            raise TurtleGraphicsError(f"bad align: {align}")
        # Parts the font tuple leaves out keep their defaults.
        family, size, style = (*font, *("Arial", 8, "normal")[len(font):])[:3]
        text, size = str(arg), abs(_number(size))
        self._screen.add(self._id, {
            "op": "text", "turtle": self._id, "at": [self._x, self._y], "text": text[:1000],
            "color": self._color[0], "family": str(family), "size": size,
            "bold": "bold" in str(style), "italic": "italic" in str(style), "align": align,
        })
        if move and align != "right":
            # There is nothing to measure the text with; this is the usual width of a letter.
            width = len(text) * size * 0.8 * (0.5 if align == "center" else 1.0)
            self._to(self._x + width, self._y, draw=False)

    def clear(self):
        self._screen.clear(self._id)

    def reset(self):
        self._screen.clear(self._id)
        self._defaults()
        self._moved()

    # -- looks -------------------------------------------------------------------

    def showturtle(self):
        self._visible = True
        self._moved()

    def hideturtle(self):
        self._visible = False
        self._moved()

    def isvisible(self):
        return self._visible

    def shape(self, name=None):
        if name is None:
            return self._shape
        if name not in _SHAPES:
            raise TurtleGraphicsError(f"there is no shape named {name}")
        self._shape = name
        self._moved()

    def shapesize(self, stretch_wid=None, stretch_len=None, outline=None):
        stretch = stretch_wid if stretch_wid is not None else stretch_len
        if stretch is None:
            return self._size, self._size, 1
        self._size = max(_number(stretch), 0.0)
        self._moved()

    def clone(self):
        copy = type(self)()
        for name in ("_x", "_y", "_angle", "_down", "_width", "_color", "_fill", "_shape", "_size",
                     "_visible", "_speed", "_full_circle"):
            setattr(copy, name, getattr(self, name))
        copy._moved()
        return copy

    def getscreen(self):
        return Screen()

    def getturtle(self):
        return self

    fd = forward
    bk = back = backward
    lt = left
    rt = right
    setpos = setposition = goto
    seth = setheading
    pos = position
    pd = down = pendown
    pu = up = penup
    width = pensize
    st = showturtle
    ht = hideturtle
    turtlesize = shapesize
    getpen = getturtle


class Turtle(RawTurtle):
    pass


Pen = RawPen = Turtle


class _TurtleScreen:
    """The one drawing area. Sizes and the title have no effect: the IDE owns the panel."""

    def bgcolor(self, *args):
        if not args:
            return _screen.background
        css, _ = _screen.color(args[0] if len(args) == 1 else args)
        _screen.background = css
        _screen.emit({"op": "background", "color": css})

    def colormode(self, cmode=None):
        if cmode is None:
            return 255 if _screen.color_scale == 255 else 1.0
        if cmode not in (1.0, 255):
            raise TurtleGraphicsError(f"bad color mode: {cmode}")
        _screen.color_scale = float(cmode)

    def mode(self, mode=None):
        if mode is None:
            return "logo" if _screen.logo else "standard"
        if mode.lower() not in ("standard", "logo"):
            raise TurtleGraphicsError(f'no turtle graphics mode "{mode}"')
        _screen.logo = mode.lower() == "logo"
        self.reset()

    def tracer(self, n=None, delay=None):
        if n is None:
            return int(_screen.animate)
        _screen.animate = bool(n)
        if _screen.animate:
            _screen.flush()

    def update(self):
        _screen.flush()

    def delay(self, delay=None):
        if delay is None:
            return 10

    def setup(self, width=None, height=None, startx=None, starty=None):
        pass

    def screensize(self, canvwidth=None, canvheight=None, bg=None):
        if bg is not None:
            self.bgcolor(bg)
        if canvwidth is None and canvheight is None and bg is None:
            return self.window_width(), self.window_height()

    def title(self, titlestring):
        pass

    def window_width(self):
        return 800

    def window_height(self):
        return 600

    def turtles(self):
        return list(_screen.turtles)

    def clear(self):
        _screen.turtles.clear()
        _screen.shapes.clear()
        _screen.full = False
        _screen.background = "white"
        _screen.animate = True
        _screen.emit({"op": "reset"})
        global _default_turtle
        _default_turtle = None

    def reset(self):
        for turtle in _screen.turtles:
            turtle.reset()

    def textinput(self, title, prompt):
        answer = input(f"{title} - {prompt} ")
        return answer or None

    def numinput(self, title, prompt, default=None, minval=None, maxval=None):
        while True:
            answer = input(f"{title} - {prompt} ")
            if not answer:
                return default
            try:
                value = float(answer)
            except ValueError:
                print("Not a number, please try again.")
                continue
            if (minval is not None and value < minval) or (maxval is not None and value > maxval):
                print(f"The number must be between {minval} and {maxval}.")
                continue
            return value

    def done(self):
        """Returns at once: the drawing stays in its panel."""
        _screen.flush()

    mainloop = exitonclick = bye = done
    clearscreen = clear
    resetscreen = reset


_the_screen = _TurtleScreen()
_default_turtle = None


def Screen():
    return _the_screen


def _default():
    global _default_turtle
    if _default_turtle is None or _default_turtle._screen is not _screen:
        _default_turtle = _screen.turtles[0] if _screen.turtles else Turtle()
    return _default_turtle


def _unsupported(name):
    def call(*args, **kwargs):
        raise TurtleGraphicsError(f"{name}() is not supported here yet")

    call.__name__ = name
    return call


def _forward_to(target, name):
    def call(*args, **kwargs):
        return getattr(target(), name)(*args, **kwargs)

    call.__name__ = name
    return call


_TURTLE_FUNCTIONS = (
    "back backward begin_fill bk circle clear clone color degrees distance dot down end_fill fd fillcolor "
    "filling forward getpen getscreen getturtle goto heading hideturtle home ht isdown isvisible left lt "
    "pd pencolor pendown pensize penup pos position pu radians reset right rt seth setheading setpos "
    "setposition setx sety shape shapesize showturtle speed st stamp teleport towards turtlesize up "
    "width write xcor ycor"
).split()
_SCREEN_FUNCTIONS = (
    "bgcolor bye clearscreen colormode delay done exitonclick mainloop mode numinput resetscreen "
    "screensize setup textinput title tracer turtles update window_height window_width"
).split()

for _name in _TURTLE_FUNCTIONS:
    globals()[_name] = _forward_to(_default, _name)
for _name in _SCREEN_FUNCTIONS:
    globals()[_name] = _forward_to(Screen, _name)
for _name in _UNSUPPORTED:
    globals()[_name] = _unsupported(_name)
    setattr(RawTurtle, _name, _unsupported(_name))
    setattr(_TurtleScreen, _name, _unsupported(_name))
del _name

__all__ = [
    "Pen", "RawPen", "RawTurtle", "Screen", "Terminator", "Turtle", "TurtleGraphicsError", "Vec2D",
    *_TURTLE_FUNCTIONS, *_SCREEN_FUNCTIONS, *_UNSUPPORTED,
]


def public_module():
    """What ``import turtle`` gets: a module of that name with the public names only."""
    module = types.ModuleType("turtle", "Turtle graphics, drawn by the IDE.")
    module.__all__ = list(__all__)
    for name in __all__:
        setattr(module, name, globals()[name])
    return module
