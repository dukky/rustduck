"""How each program answers `eval`: start of the line with the number, view (s = side to move, w = White), start of the last line of the answer."""
S = "NNUE evaluation"
FORM = {"rd-ctl": ("eval", "s", "eval"), "rd-xray": ("eval", "s", "eval"), "rd-pairs": ("eval", "s", "eval"), "rd-tenth": ("eval", "s", "eval"), "rd-1.1": ("eval", "s", "eval"), "rd": ("eval", "s", "eval"), "stockfish-19": (S, "s", "Final evaluation"), "stockfish-18": (S, "w", "Final evaluation"),
        "gaia-4.5.2": ("NNUE eval:", "s", "Layer stack"), "gaia-4.4.4": ("NNUE eval:", "s", "Layer stack"), "gaia-4.3.0": ("NNUE eval:", "s", "Output bucket"), "gaia-4.2.6": ("NNUE eval:", "s", "Output bucket"),
        "triumviratus-9.0": (S, "s", S), "triumviratus-8.1": (S, "s", S), "triumviratus-8.0": (S, "s", S), "triumviratus-7.0": (S, "s", S), "triumviratus-6.0": ("eval", "s", "eval"),
        "coda-0.9.2": (S, "w", S), "coda-0.9.3": (S, "w", S), "coda-0.9.4": (S, "w", S), "coda-0.9.5": (S, "w", S),
        "reckless-0.9.0": ("", "w", ""), "integral-8": ("info cp", "s", "info normalized"), "plentychess-8.0.0": ("", "s", ""), "viridithas-20": ("", "s", ""), "viridithas-19": ("", "s", ""),
        "obsidian-16.0": ("Evaluation:", "w", "Evaluation:"), "caissa-2.0": ("Evaluation:", "s", "W:")}
