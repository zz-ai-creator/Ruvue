"""Scroll, change component state, evict and re-enter the last row."""


def fixed_actions(n):
    actions = [{"wheel":{"at":[30,80],"deltaY":10000000}},
        {"assertVisible":f"Row {n-1} value 0"},
        {"click": f"Row {n-1} value 0"},
        {"assertVisible": f"Row {n-1} value 1"},
        {"wheel": {"at": [30,80], "deltaY": -10000000}},
        {"assertVisible": "Row 0 value 0"},
        {"wheel": {"at": [30,80], "deltaY": 10000000}},
        {"assertVisible": f"Row {n-1} value 1"},
    ]
    for value in range(1, 12):
        actions.extend([{"click": f"Row {n-1} value {value}"},
                        {"assertVisible": f"Row {n-1} value {value+1}"}])
    return actions
