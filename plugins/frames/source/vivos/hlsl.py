"""Turns the living frames of the page (GLSL) into the plugin's drawings (HLSL).

    python hlsl.py      writes ../../shaders/living/*.hlsl

Only what these drawings use is understood: it is not a translator for any GLSL.
"""
import pathlib, re

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE.parent.parent / "shaders" / "living"
# The page's name, the plugin's, and what each number of K is.
ALL = {
    "dragon": ("dragon", "A mechanical dragon: toothed gates close over the picture.\n// K: 0 how open, 1-2 where it looks, 3 anger, 4 blink, 5 steam."),
    "tibmec": ("sawshark", "A mechanical shark: two rows of teeth turn like a saw.\n// K: as the dragon's; 6 turn of the saw."),
    "garras": ("claws", "A rusty hand with blades scratches the picture.\n// K: 0-1 where it is, 2-5 each finger's tap, 6 age of the scratch, 7-8 from, 9-10 to, 11 how far."),
    "acecho": ("stalker", "Somebody looks from behind the picture, each time with another mask.\n// K: 0 angle, 1 how much shows, 2 tilt, 3 turn, 4 mask, 5 the knife's heading, 6-7 the fist, 8 age of the crack, 9-10 where, 11 whether the knife shows."),
    "parca": ("reaper", "The Reaper holds the picture from behind.\n// K: 0 breath, 1-2 where it looks, 3 angle of the scythe, 4 slash, 5 fingers, 6 eyes, 7 blink."),
    "sables": ("sabers", "Two swords of light.\n// K: 0-2 x, y and heading of one, 3-5 of the other, 6 clash, 7-8 where, 9-10 how fast each turns, 11 length."),
    "naves": ("dogfight", "The picture is a moon with four ships around it.\n// K: 0-3 angle of each, 4 shot, 5 age of the blast, 6-8 where, 9 haste, 10 who shoots."),
    "tormenta": ("storm", "Lightning between the poles of a ring of coils.\n// K: 0 how near the mouse is, 1-2 where, 3 discharge, 4 turn, 5-6 from which pole to which, 7 how strong."),
    "jade": ("jade", "A jade dragon curls around the picture.\n// K: 0 angle of its head, 1 wave, 2 mouth, 3 fire, 4 turn towards you, 5 blink."),
    "gato": ("cat", "A cat walks on the rim.\n// K: 0-1 where, 2 heading, 3 step, 4 sitting, 5 in the air, 6 turn of the head, 7 head up, 8 tail, 9 blink, 10 crouched, 11 walking."),
    "koi": ("koi", "Two koi seen from above.\n// K: 0-4 x, y, heading, fins and bend of one, 5-9 of the other, 10 age of the ripple, 11-12 where."),
    "pulpo": ("octopus", "An octopus holds the picture with its arms.\n// K: 0 lets go, 1 squeezes, 2-3 where it looks, 4 blink, 5 breath."),
    "tiburon": ("shark", "A shark swims around and leaps over the picture.\n// K: 0-1 where, 2 heading, 3 tail, 4 mouth, 5 leap, 6 angle, 7 age of the splash, 8 bend."),
}
TYPES = {"vec2": "float2", "vec3": "float3", "vec4": "float4", "bvec3": "bool3", "mat2": "float2x2"}
WORDS = {"mix": "lerp", "fract": "frac", "not": "!", "Mat": "Mat"}
MATRICES = {"acecho": ["RL", "RG"], "jade": ["GY"], "gato": ["HY", "HP"], "tiburon": ["R"], "comun": ["MM"]}


def closing(text, at):
    """Where the bracket that opens at `at` closes."""
    pairs, deep = {"(": ")", "[": "]", "{": "}"}, 0
    a, b = text[at], pairs[text[at]]
    for i in range(at, len(text)):
        deep += (text[i] == a) - (text[i] == b)
        if deep == 0:
            return i
    raise ValueError(text[at : at + 80])


def parts(text):
    """What the commas separate."""
    out, deep, last = [], 0, 0
    for i, c in enumerate(text):
        deep += (c in "([{") - (c in ")]}")
        if c == "," and deep == 0:
            out.append(text[last:i])
            last = i + 1
    return out + [text[last:]]


def calls(text):
    """Arrays, makers of one number, and the functions called otherwise."""
    i, out = 0, ""
    while i < len(text):
        array = re.compile(r"\b(vec[23]|float|int)\[\d+\]\(").match(text, i)
        name = re.compile(r"[A-Za-z_]\w*").match(text, i)
        if array:
            end = closing(text, array.end() - 1)
            out += "{" + calls(text[array.end() : end]) + "}"
            i = end + 1
            continue
        if not name:
            out += text[i]
            i += 1
            continue
        word, i = name.group(), name.end()
        if i < len(text) and text[i] == "(":
            end = closing(text, i)
            inside = text[i + 1 : end]
            several = len(parts(inside))
            if word in TYPES and several == 1:
                out += f"(({TYPES[word]})({calls(inside)}))"
                i = end + 1
                continue
            if word == "atan" and several == 2:
                word = "atan2"
            elif word == "Mat":
                word = "made"
        out += TYPES.get(word) or WORDS.get(word) or word
    return out


def primary(text, at):
    """Where the value that begins at `at` ends."""
    i = at
    word = re.compile(r"[A-Za-z_]\w*").match(text, i)
    i = word.end() if word else i
    while i < len(text) and text[i] in "([.":
        if text[i] == ".":
            i = re.compile(r"\.\w+").match(text, i).end()
        else:
            i = closing(text, i) + 1
    return i


def products(text, names):
    """A matrix by a vector is `mul`, and the other way round for its columns."""
    one = re.compile(r"(?<![\w.])(?:rot(?=\()|(?:%s)(?![\w(]))" % "|".join(names + ["_none_"]))
    at = 0
    while found := one.search(text, at):
        end = primary(text, found.start())
        matrix = text[found.start() : end]
        if text[end : end + 1] == "*":
            last = primary(text, end + 1)
            new = f"mul({text[end + 1:last]},{matrix})"
            text = text[: found.start()] + new + text[last:]
            at = found.start() + len("mul(")
        elif text[found.start() - 1] == "*":
            first = re.search(r"[\w.]+$", text[: found.start() - 1]).start()
            new = f"mul({matrix},{text[first:found.start() - 1]})"
            text = text[:first] + new + text[end:]
            at = first + len(new)
        else:
            at = end
    return text


def globals_(text):
    """What is outside of any function is the drawing's own."""
    out, deep, i = "", 0, 0
    begin = True
    while i < len(text):
        if deep == 0 and begin and not text[i].isspace() and text[i] != ";":
            if text[i] == "#":
                end = text.find("\n", i)
                out += text[i : end + 1]
                i = end + 1
                continue
            stop = re.compile(r"[;{(=]").search(text, i)
            if stop and not (stop.group() in "({" and not text[i : stop.start()].strip().startswith("const")):
                out += "static "
            begin = False
        c = text[i]
        deep += (c in "{(") - (c in "})")
        out += c
        begin = begin or deep == 0 and c in ";}"
        i += 1
    return out


def lines(text):
    """One thing in each line."""
    out, deep, round_, line = [], 0, 0, ""
    for raw in re.split(r"(?m)(^#.*$)", text):
        if raw.startswith("#"):
            out.append(raw.strip())
            continue
        for c in re.sub(r"\s+", " ", raw):
            round_ += (c == "(") - (c == ")")
            if round_ == 0 and c in "{}" and "={" not in line.replace(" ", "") + c and not line.count("{"):
                if c == "}":
                    if line.strip():
                        out.append("    " * deep + line.strip())
                    deep -= 1
                    out.append("    " * deep + "}")
                else:
                    out.append("    " * deep + line.strip() + " {")
                    deep += 1
                line = ""
                continue
            line += c
            if c == ";" and round_ == 0:
                if line.strip() == ";" and out[-1].strip() == "}":
                    out[-1] += ";"
                else:
                    out.append("    " * deep + line.strip())
                line = ""
    text = "\n".join(out)
    text = re.sub(r"\n(\w[^\n]*\{\n)", r"\n\n\1", text)
    return wrapped(text).strip() + "\n"


def wrapped(text):
    """Long ones go on in the next line, after a comma or before a sign."""
    out = []
    for line in text.split("\n"):
        ahead = " " * (len(line) - len(line.lstrip()))
        while len(line) > 110 and not line.startswith("#"):
            cut = max((m.end() for m in re.finditer(r",|(?<=[\w)])(?=[*+])", line[:110])), default=0)
            if cut <= len(ahead) + 8:
                break
            out.append(line[:cut].rstrip())
            line = ahead + "    " + line[cut:].lstrip()
        out.append(line)
    return "\n".join(out)


def turned(name, text):
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    text = text.replace("\r", "")
    if name == "comun":
        # Its one matrix is called as other things are elsewhere.
        at = text.index("mat2 m=")
        end = text.index("}\n", at)
        text = text[:at] + re.sub(r"(?<![\w.])m(?![\w.])", "MM", text[at:end]) + text[end:]
    text = products(text, MATRICES.get(name, []))
    text = calls(text)
    text = re.sub(r"\bK\[", "KEPT[", text)
    while (at := text.find("KEPT[")) >= 0:
        end = closing(text, at + 4)
        text = f"{text[:at]}K({text[at + 5:end]}){text[end + 1:]}"
    text = re.sub(r"\bconst (float)", r"static const \1", text)
    text = re.sub(r"for\((int \w+)=(CERO[^;]*);", r"[loop] for(\1=\2;", text)
    text = text.replace("CERO", "ZERO")
    return text


def write(name, head, text):
    text = globals_(text).replace("static static", "static")
    # A maker of several numbers reads better with a space after each comma.
    text = re.sub(r",(?=\S)", ", ", lines(text))
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"{name}.hlsl").write_text(head + "\n" + text, encoding="utf-8", newline="\n")


def main():
    note = "// Made by `source/vivos/hlsl.py` from `source/vivos/%s.glsl`.\n"
    common = (HERE / "comun.glsl").read_text(encoding="utf-8")
    common = common[common.index("mat2 rot(") :]
    head = """// What the living frames are drawn with. In each one, p goes from -1.8 to 1.8,
// up and to the right, and the picture is the circle of radius 1. Its own file
// says `map` (how far a point is from it), `mat` (what it is made of), `luces`
// (its lights) and `prepara` (what does not change from a pixel to another).
// `end.hlsl` goes after all.
// What it is doing is in K: see `src/living.rs`.
""" + note % "comun" + """#pragma warning(disable: 3571 3570 3557 4000 3206)

cbuffer Place : register(b0) {
    // The square it is drawn in, in pixels of the target.
    float2 CORNER;
    float SIDE;
    float T;
    float SOLID;
    float SLICE;
    // Nought, which the compiler does not know: loops stay loops.
    int ZERO;
    // How many looks for each pixel, across and down.
    int LOOKS;
    float4 KS[4];
};

#define PI 3.14159265
#define TAU 6.2831853
#define sat saturate
#define ss smoothstep
#define RANGO 1.8
#define mod(x, y) ((x) - (y) * floor((x) / (y)))

static float PX;

float K(int i) {
    return KS[i >> 2][i & 3];
}
"""
    text = turned("comun", common)
    struct = "struct Mat{float3 c;float g;float3 e;float m;};"
    assert struct in text
    text = text.replace(struct, struct + "Mat made(float3 c,float g,float3 e,float m){Mat o;o.c=c;o.g=g;o.e=e;o.m=m;return o;}")
    write("common", head, text)
    end = (HERE / "fin.glsl").read_text(encoding="utf-8")
    ray = end[end.index("#define PASA_DE_LARGO") : end.rindex("#endif")]
    plates = (HERE / "placas.glsl").read_text(encoding="utf-8")
    ray_of_plates = re.search(r"#define RAYO_PLACAS (.*)", plates).group(1)
    plates = re.sub(r"#define (PROPIO|RAYO_PLACAS.*)\n", "", plates)
    for name, (key, what) in ALL.items():
        own = (HERE / f"{name}.glsl").read_text(encoding="utf-8")
        own = own.replace("//PLACAS", plates)
        own = own.replace("RAYO_PLACAS", ray_of_plates) if "RAYO_PLACAS" in own else own + "\n" + ray
        write(key, f"// {what}\n" + note % name, turned(name, own))


main()
