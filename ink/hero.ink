; hero.ink — a posed masked figure, authored in the construct language.
; The engine is fixed; this file is the drawing. `t` in [0,1] animates it.

(bg #0b0f1a)

; ── moon ────────────────────────────────────────────────────────────────────
(circle 712 250 92 #dfe7f4)
(circle 712 250 66 #f7faff)
(hatch (list (v 600 150) (v 830 150) (v 830 350) (v 600 350)) 0.55 13 1.4 #b9c6de)

; ── skyline ─────────────────────────────────────────────────────────────────
(rect 30 800 130 300 #10141f)
(rect 175 745 95 355 #0e1220)
(rect 690 790 170 310 #10141f)
(rect 815 855 85 255 #0d111c)

; ── pose (FK-ish, in language) ──────────────────────────────────────────────
(let tau TAU)
(let sway (* 18 (sin (* t tau))))
(let nod (* 4 (cos (* t tau))))

(let neck (v 450 640))
(let shl (v 330 678))
(let shr (v 570 678))
(let elbowR (v (+ 700 sway) (- 560 nod)))
(let wristR (v (+ 790 (* 0.4 sway)) 420))
(let elbowL (v (- 250 sway) 800))
(let wristL (v 280 940))

; ── torso ───────────────────────────────────────────────────────────────────
(poly (list shl shr (v 540 1120) (v 360 1120)) #b3202a)
(poly (list (v 450 690) shr (v 540 1120) (v 450 1120)) #8f1620)
(hatch (list (v 450 690) shr (v 540 1120) (v 450 1120)) 1.15 12 1.4 #5e0d15)
; costume webbing (two clipped line families)
(hatch (list shl shr (v 540 1120) (v 360 1120)) 0.72 34 1.15 #6e1018)
(hatch (list shl shr (v 540 1120) (v 360 1120)) -0.72 34 1.15 #6e1018)

; ── arms ────────────────────────────────────────────────────────────────────
(capsule shl elbowL 46 38 #b3202a 2 #05070c)
(capsule elbowL wristL 38 30 #b3202a 2 #05070c)
(capsule shr elbowR 48 40 #b3202a 2 #05070c)
(capsule elbowR wristR 40 32 #b3202a 2 #05070c)

; ── neck + head ─────────────────────────────────────────────────────────────
(capsule (v 450 640) (v 450 588) 34 40 #b3202a 2 #05070c)
(ellipse 450 540 80 94 #b3202a)
(web 450 540 80 94 12 4 100 1.35 #05070c)

; eyes (angled teardrops: black socket, white lens)
(poly (list (v 400 518) (v 446 500) (v 452 532) (v 408 546)) #05070c)
(poly (list (v 500 518) (v 454 500) (v 448 532) (v 492 546)) #05070c)
(poly (list (v 408 520) (v 444 507) (v 448 528) (v 412 538)) #f6f9ff)
(poly (list (v 492 520) (v 456 507) (v 452 528) (v 488 538)) #f6f9ff)

; ── emblem ──────────────────────────────────────────────────────────────────
(circle 450 830 15 #05070c)
(rect 444 806 12 48 #05070c)
(line 450 818 410 796 4 #05070c)
(line 450 818 490 796 4 #05070c)
(line 450 836 406 854 4 #05070c)
(line 450 836 494 854 4 #05070c)

; ── parapet in front (occludes the hips → waist-up) ─────────────────────────
(rect 0 1090 900 310 #171b28)
(line 0 1090 900 1090 6 #05070c)
