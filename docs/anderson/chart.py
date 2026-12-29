import gi

gi.require_version("Rsvg", "2.0")
from gi.repository import Rsvg

ink, teal, orange, grid = "#18384a", "#007e6b", "#cf480b", "#dce6eb"
parts = []


def label(x, y, s, size=16, anchor="start", color=ink, weight=400):
    parts.append(f'<text x="{x}" y="{y}" font-size="{size}" text-anchor="{anchor}" '
                 f'fill="{color}" font-weight="{weight}">{s}</text>')


def path(points, color, width=1, fill="none", extra=""):
    coords = " ".join(f"{x},{y}" for x, y in points)
    parts.append(f'<polyline points="{coords}" stroke="{color}" fill="{fill}" '
                 f'stroke-width="{width}" {extra}/>')


def dot(x, y, color):
    parts.append(f'<circle cx="{x}" cy="{y}" r="4" fill="white" stroke="{color}" stroke-width="2"/>')



def save(name):
    svg = "".join(parts) + "</svg>"
    Rsvg.Handle.new_from_data(svg.encode()).get_pixbuf().savev(name+".png", "png", [], [])
