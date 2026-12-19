"""Runs inside KiCad's own container. Prints what KiCad sees in each board, as JSON.

For each pad and piece of copper it finds the server's claim, and measures how far KiCad's shape and the claim differ.
`past` is how far KiCad's shape reaches past what the server says the copper is within. `short` is how far it falls
short of the claimed outline along x and y. `covers` says whether it covers each box that the server says it covers.
Lengths are in nanometres, as KiCad keeps them."""

import json
import math
import sys

import pcbnew


def shape_of(item, layer, error, side):
    poly = pcbnew.SHAPE_POLY_SET()
    item.TransformShapeToPolygon(poly, layer, 0, error, side)
    return poly


def corners(poly):
    line = poly.Outline(0)
    return [(line.CPoint(i).x, line.CPoint(i).y) for i in range(line.PointCount())]


def away(x, y, core, slant):
    """How far a point is from the core of a piece, which is a box, or a line at 45 degrees if it has a slant."""
    x0, y0, x1, y1 = core
    if not slant:
        return math.hypot(max(x0 - x, 0, x - x1), max(y0 - y, 0, y - y1))
    p0, p1, q0, q1 = slant
    ends = [(u, p0 - u) if p0 == p1 else (u, u - q0) for u in (x0, x1)]
    (ax, ay), (bx, by) = ends
    if {ay, by} != {y0, y1}:
        return math.inf  # the line isn't a diagonal of the box
    if ax == bx:
        return math.hypot(x - ax, y - ay)
    at = min(1, max(0, ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2)))
    return math.hypot(x - ax - at * (bx - ax), y - ay - at * (by - ay))


def past(points, pieces):
    """How far the furthest of these points is outside every piece's reach. The shapes here are convex, and so is the
    union of a track's pieces, so the corners are enough."""
    return max(min(away(x, y, core, slant) - radius for core, radius, slant in pieces) for x, y in points)


def covers(poly, inner):
    """Whether each corner of the box is in the shape. Every shape here is convex, so that covers the whole box."""
    x0, y0, x1, y1 = inner
    return all(poly.Collide(pcbnew.VECTOR2I(x, y), 200) for x in (x0, x1) for y in (y0, y1))


def read(path, claims):
    board = pcbnew.LoadBoard(path)
    seen = []
    items = [(f"pad {f.GetReference()}.{p.GetNumber()}", p) for f in board.GetFootprints() for p in f.Pads()]
    items += [("plate", d) for d in board.GetDrawings() if d.GetLayer() in (pcbnew.F_Cu, pcbnew.B_Cu)]
    items += [("via" if t.Type() == pcbnew.PCB_VIA_T else "track", t) for t in board.GetTracks()]
    for name, item in items:
        front, back = item.IsOnLayer(pcbnew.F_Cu), item.IsOnLayer(pcbnew.B_Cu)
        layer = pcbnew.F_Cu if front else pcbnew.B_Cu
        inside = shape_of(item, layer, 100, pcbnew.ERROR_INSIDE)
        points = corners(inside)
        box = [f(p[k] for p in points) for f in (min, max) for k in (0, 1)]
        best = None
        for claim in claims:
            kind = claim["item"] if claim["item"].startswith("pad") else claim["item"].rstrip("0123456789")
            if kind != name or claim["net"] != item.GetNetname() or (claim["front"], claim["back"]) != (front, back):
                continue
            short = max(abs(a - b) for a, b in zip(claim["box"], box))
            if best is None or short < best["short"]:
                best = dict(match=claim["item"], short=short, past=past(points, claim["pieces"]),
                            covers=all(covers(inside, inner) for inner in claim["inner"]))
        seen.append(dict(name=name, net=item.GetNetname(), front=front, back=back, box=box, **(best or {})))
    edge = board.GetBoardEdgesBoundingBox()
    return dict(items=seen, width=edge.GetWidth(), height=edge.GetHeight(), copper=board.GetCopperLayerCount())


jobs = json.load(open(sys.argv[1]))
print("RESULT " + json.dumps([read(job["board"], job["claims"]) for job in jobs]))
