# smooth limbs, thin skins and rows of spines
neck = [[0, 0, 0, 0.5], [1, 0.5, 0, 0.4], [1.3, 1.7, 0, 0.17], [0.7, 2.4, 0, 0.14], [1.2, 3.1, 0, 0.2], [1.9, 3, 0, 0.12], [2.9, 2.6, 0, 0.01]]
tail_line = [[0, 0, 0, 0.5], [-1.2, 0.1, 0, 0.42], [-2.4, -0.5, 0.2, 0.2], [-3.6, 0.2, 0.7, 0.02]]
crest = strung(neck, 18, (i, r) => limb([[0, r * 0.8, 0, 0.05], [-0.03, r + 0.12, 0, 0.03], [-0.1, r + 0.3, 0, 0.003]]), [-1, 0.6, 0], 0.15, 0.75)
wrist = [-0.4, 1.9, 1.5]
tips = [[0.4, 3.4, 3.2], [-1.4, 2.4, 3.8], [-2.6, 1.0, 2.8], [-2.2, 0.1, 0.8]]
finger = tip => limb([[...wrist, 0.07], [...((wrist + tip) / 2 + [0, 0.25, 0]), 0.05], [...tip, 0.01]])
web = (a, b) => sheet(wrist, a, b, 0.012, -0.15, 0.6)
half_wing = any([limb([[0.2, 0.3, 0.2, 0.2], [0.3, 1.4, 0.8, 0.12], [...wrist, 0.09]])
  , finger(tips.x), finger(tips.y), finger(tips.z), finger(tips.w), web(tips.x, tips.y), web(tips.y, tips.z), web(tips.z, tips.w)])
wings = p => half_wing([p.x, p.y, abs(p.z)])
bird = any([limb(neck), limb(tail_line), crest, wings])
picture = clay(bird, sides([-0.4, 1.4, 0], 3.6))
