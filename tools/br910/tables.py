import json

from config import here
from results import keys


def render():
    d = json.loads((here / "summary.json").read_text())
    ev = json.loads((here / "evidence.json").read_text())
    out = [
        "# BR9–BR10 实测数据",
        "",
        "## 五类新修改",
        "",
        "每格依次为墙钟、rustc 包装器累计、链接累计，单位秒。墙钟包含所需的 prepare，三项计时关系见[测量设计](README.zh-CN.md)。",
        "",
        "|组|Ruvis|Runtime|内置 button 后端|Rufluent 公共|RButton Rust|",
        "|---|---:|---:|---:|---:|---:|",
    ]
    for p, g in d.items():

        def fmt(x):
            return " / ".join(
                f"{x[k] / 1000:.2f}" for k in ("wall", "compile_sum", "link_sum")
            )

        out.append("|" + p + "|" + "|".join(fmt(g[k + "_edit"]) for k in keys) + "|")
    out += [
        "",
        "## 5 次修改与 5 次恢复",
        "",
        "|组|修改 s|其中准备 s|修改 rustc 累计 s|修改链接累计 s|修改命中|恢复 s|恢复命中|",
        "|---|---:|---:|---:|---:|---:|---:|---:|",
    ]

    def rate(x):
        if "hits" not in x:
            return "未启用"
        n = x["hits"] + x["miss"]
        return f"{x['hits']}/{n}" if n else "无可缓存请求"

    for p, g in d.items():
        a, b = g["edit"], g["restore"]
        out.append(
            "|"
            + p
            + "|"
            + "|".join(
                f"{a[k] / 1000:.2f}"
                for k in ("wall", "prep", "compile_sum", "link_sum")
            )
            + f"|{rate(a)}|{b['wall'] / 1000:.2f}|{rate(b)}|"
        )
    out += [
        "",
        "## 磁盘检查点",
        "",
        "单位 MiB。混合与追加测试为累计值，包含前一检查点的产物。最后两列记录组合构建的额外墙钟和同名 rlib 多变体组数变化。",
        "",
        "|组|统一入口产物|缓存|统一合计|混合合计|追加测试合计|混合额外 s|变体组|",
        "|---|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for p, g in d.items():
        a, b, c = g["unified"], g["mixed"], g["standalone"]
        z = ev[p]["variants"]
        out.append(
            f"|{p}|{a['target']:.1f}|{a['cache']:.1f}|{a['total']:.1f}|{b['total']:.1f}|{c['total']:.1f}|{b['wall'] / 1000:.2f}|{len(z['base'])} → {len(z['mixed'])}|"
        )
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    (here / "results.zh-CN.md").write_text(render(), encoding="utf-8")
