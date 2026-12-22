; NIGHT WATCH - original night-rooftop comic panel, authored live in Ink.
; Plate 1190 x 1400. Moon backlight top-right, three skyline planes,
; brick parapet foreground, crouched figure with foreshortened near leg.
; One form per line: the live session appends these in draw order.
; Passes: helpers > sky > skyline > roof > construction > block-in >
; shadow shapes > interior ink > rim light > detail > atmosphere.

; ---- 00 helpers -----------------------------------------------------------
(def ink0 #05080f)
(def ink1 #0a0e18)
(def ink2 #101828)
(def ink3 #1a2438)
(def edge #dfe8ff)
(def cold #26324e)
(def stone #3a4a6a)
(def joint #0a1220)
(defn cl (pts w tau) (stroke-role contour #0a0e18 w 0.14 0.22 tau pts))
(defn jl (pts w tau) (stroke-role interior #0a0e18 w 0.26 0.32 tau pts))
(defn rl (pts w tau) (stroke-role accent edge w 0.2 0.26 tau pts))
(defn wl (pts w tau) (stroke-role accent stone w 0.3 0.22 tau pts))
(defn hl2 (pts w tau) (stroke-role hatch cold w 0.4 0.2 tau pts))
(defn mass (pts tau) (patch flat ink1 tau pts))
(defn dmass (pts tau) (patch flat ink2 tau pts))
(defn shadow (pts tau) (patch flat ink0 tau pts))

; ---- 01 sky: night gradient + moon glow ------------------------------------
(vgrad 0.00 #070b16  0.30 #0b1020  0.52 #101a30  0.62 #16223c  0.72 #101a2c  1.00 #0a0f1e)
(halo 880 300 430 #8fa4d8 0.35)
(halo 880 300 250 #dfe8ff 0.5)
(halo 300 1150 480 #1c2a44 0.22)
(defn star (i)
  (let ((x (* (hash i 11) 1160))
        (y (* (pow (hash i 12) 1.3) 640))
        (dx (- x 880))
        (dy (- y 300))
        (d2 (+ (* dx dx) (* dy dy))))
    (if (> d2 26000)
      (dot x y (+ 0.5 (* 1.3 (pow (hash i 13) 3))) (alpha #cdd8f2 (+ 0.15 (* 0.5 (hash i 14)))) (+ 0.004 (* 0.05 (hash i 15))))
      nil)))
(map star (range 0 110 1))

; ---- 02 the moon ------------------------------------------------------------
(patch flat #e9eddf 0.64 (list (vec 880 182) (vec 920 188) (vec 950 210) (vec 962 244) (vec 958 282) (vec 938 312) (vec 906 330) (vec 868 332) (vec 836 316) (vec 816 286) (vec 812 248) (vec 824 212) (vec 850 190)))
(dot 916 236 7 #c9cfb8 0.66)
(dot 884 272 5 #c9cfb8 0.68)
(dot 936 278 4 #c9cfb8 0.7)
(dot 862 226 4 #d4dabe 0.72)

; ---- 03 far skyline: foggy first plane --------------------------------------
(fill-poly-role flat #232c45 0.32 60 640 160 618 210 636 268 600 330 622 372 606 430 626 470 596 520 616 566 588 620 608 668 574 710 590 760 566 810 590 860 572 910 592 960 578 1010 594 1060 570 1110 592 1130 606 1130 700 60 700)

; ---- 04 mid skyline: chimneys and stacks ------------------------------------
(fill-poly-role flat #161e33 0.4 40 620 120 596 168 614 214 592 260 610 310 578 356 600 402 566 448 588 496 560 540 584 586 552 630 570 674 548 716 562 760 540 806 558 850 536 896 554 940 528 984 550 1030 528 1074 548 1120 560 1136 574 1136 740 40 740)

; ---- 05 near skyline: darkest plane, tower, water tank -----------------------
(fill-poly-role flat #0c1322 0.5 40 700 150 640 190 660 240 630 250 700 40 700)
(fill-poly-role flat #0c1322 0.52 560 700 620 560 660 584 700 560 760 700 560 700)
(fill-poly-role flat #0c1322 0.54 800 700 860 540 900 540 940 700 800 700)
(fill-poly-role flat #0c1322 0.5 980 700 1030 590 1120 590 1136 700 980 700)
(polyline-role interior #0c1322 3 0.6 (vec 860 540) (vec 872 470) (vec 884 540))
(dot 884 470 2.2 #ff5a4a 0.62)
(fill-poly-role flat #0a1120 0.56 300 700 344 610 372 610 380 634 428 634 436 700 300 700)
(defn win (i)
  (let ((x (+ 70 (* (hash i 21) 1040)))
        (y (+ 560 (* (hash i 22) 120)))
        (p (hash i 23)))
    (if (> p 0.5)
      (dot x y (+ 1.2 (* 1.1 (hash i 24))) (alpha #f5d98a (+ 0.35 (* 0.4 (hash i 25)))) (+ 0.5 (* 0.1 (hash i 26))))
      nil)))
(map win (range 0 80 1))

; ---- 06 roof plane + parapet ------------------------------------------------
(fill-poly-role flat #0a0f1c 0.66 40 700 1136 700 1136 940 40 940)
(fill-poly-role flat #0d1524 0.72 40 905 1136 905 1136 1400 40 1400)
(fill-poly-role flat #182338 0.76 40 895 1136 895 1136 915 40 915)
(polyline-role contour #0d1524 3 0.78 (vec 40 915) (vec 520 916) (vec 1136 915))
(shadow (list (vec 60 940) (vec 1120 940) (vec 1120 986) (vec 60 986)) 0.7)
(wl (list (vec 640 896) (vec 850 894) (vec 1120 897)) 2.6 0.8)

; ---- 07 brickwork: courses + staggered joints --------------------------------
(defn brow (i)
  (let ((y (+ 950 (* i 29)))
        (jit (* 4 (- (hash i 5) 0.5))))
    (if (< y 1390)
      (stroke-role hatch joint 2.4 0.2 0.1 (+ 0.03 (* 0.02 i)) (vec 44 (+ y jit)) (vec 620 (+ y (* 2 jit))) (vec 1132 (+ y jit)))
      nil)))
(map brow (range 0 16 1))
(defn jcol (k)
  (let ((row (floor (/ k 16)))
        (col (* 16 (frac (/ k 16))))
        (y (+ 951 (* row 29)))
        (x (+ 58 (* col 66) (* 30 (hash row 3))))
        (p (hash (+ k 7) 5)))
    (if (> p 0.42)
      (polyline-role interior joint 2.0 (+ 0.05 (* 0.002 k)) (vec x (+ y 8)) (vec x (+ y 27)))
      nil)))
(map jcol (range 0 240 1))
(polyline-role contour #0d1524 2.4 0.86 (vec 520 895) (vec 560 899) (vec 600 896))

; ---- 08 figure construction (visible pass, later painted over) ---------------
(stroke-closed-role construction #33415f 1.3 0.05 (loop 458 660 54 36))
(stroke-closed-role construction #33415f 1.3 0.08 (loop 458 700 90 32))
(stroke-closed-role construction #33415f 1.2 0.1 (loop 470 795 64 30))
(stroke-role construction #33415f 1.4 0 0 0.12 (vec 458 560) (vec 458 700) (vec 470 795) (vec 560 830) (vec 620 880))
(stroke-role construction #33415f 1.4 0 0 0.14 (vec 470 712) (vec 395 760) (vec 350 830))
(stroke-role construction #33415f 1.2 0 0 0.16 (vec 495 725) (vec 545 772) (vec 522 830))
(stroke-role construction #33415f 1.2 0 0 0.18 (vec 440 800) (vec 360 845) (vec 415 900))
(stroke-role construction #2c3a58 1.2 0 0 0.2 (vec 120 760) (vec 1136 760))

; ---- 09 figure block-in: silhouette masses ----------------------------------
(mass (list (vec 452 596) (vec 490 612) (vec 508 648) (vec 505 684) (vec 512 706) (vec 516 730) (vec 508 762) (vec 492 788) (vec 470 806) (vec 442 812) (vec 416 802) (vec 405 780) (vec 402 752) (vec 396 728) (vec 384 706) (vec 380 676) (vec 392 646) (vec 410 616) (vec 430 600)) 0.3)
(mass (list (vec 448 772) (vec 508 776) (vec 560 782) (vec 596 800) (vec 604 828) (vec 590 852) (vec 556 858) (vec 508 848) (vec 462 830) (vec 434 806)) 0.34)
(mass (list (vec 566 838) (vec 598 838) (vec 618 852) (vec 628 872) (vec 632 894) (vec 622 906) (vec 596 904) (vec 576 890) (vec 558 864)) 0.36)
(mass (list (vec 448 702) (vec 478 712) (vec 466 748) (vec 428 772) (vec 392 786) (vec 358 806) (vec 338 826) (vec 342 846) (vec 362 852) (vec 386 844) (vec 414 822) (vec 440 792) (vec 456 758)) 0.38)
(dmass (list (vec 486 726) (vec 516 742) (vec 536 768) (vec 540 792) (vec 528 808) (vec 506 806) (vec 492 788) (vec 484 760)) 0.4)
(dmass (list (vec 420 806) (vec 398 830) (vec 382 858) (vec 396 884) (vec 424 890) (vec 448 878) (vec 456 852) (vec 448 824)) 0.42)

; ---- 10 scarf: knot + three wind-torn strands --------------------------------
(mass (list (vec 438 682) (vec 472 682) (vec 478 706) (vec 452 716) (vec 428 700)) 0.54)
(patch flat ink3 0.46 (list (vec 448 688) (vec 470 694) (vec 452 712) (vec 420 722) (vec 350 716) (vec 288 700) (vec 232 686) (vec 196 672) (vec 210 660) (vec 260 668) (vec 330 682) (vec 402 686)))
(patch flat #22304c 0.5 (list (vec 448 700) (vec 430 712) (vec 368 724) (vec 300 730) (vec 246 722) (vec 208 706) (vec 232 692) (vec 292 700) (vec 360 704) (vec 420 700)))
(patch flat #22304c 0.52 (list (vec 462 676) (vec 430 664) (vec 372 648) (vec 310 634) (vec 258 620) (vec 224 606) (vec 240 596) (vec 296 610) (vec 358 626) (vec 420 644) (vec 456 660)))

; ---- 11 eyes: moonlit glow under the hood ------------------------------------
(dot 478 668 3.2 #dff0ff 0.6)
(dot 497 673 2.6 #b8d4f5 0.62)

; ---- 12 hard cast shadows (moon top-right, thrown bottom-left) ---------------
(shadow (list (vec 340 905) (vec 640 905) (vec 560 962) (vec 420 968) (vec 280 946) (vec 230 928)) 0.84)

; ---- 13 interior ink: structure through the silhouette ------------------------
(jl (list (vec 446 640) (vec 470 652) (vec 492 668)) 3.2 0.9)
(jl (list (vec 438 700) (vec 468 712) (vec 496 726)) 3.4 0.91)
(jl (list (vec 508 742) (vec 486 766) (vec 458 784)) 3.2 0.92)
(jl (list (vec 452 806) (vec 470 816) (vec 492 824)) 3 0.93)
(jl (list (vec 512 788) (vec 548 800) (vec 578 822)) 3.6 0.94)
(jl (list (vec 586 852) (vec 596 872) (vec 590 892)) 3 0.95)
(jl (list (vec 608 880) (vec 622 890) (vec 626 900)) 2.6 0.96)
(jl (list (vec 462 726) (vec 440 754) (vec 416 780)) 3.2 0.97)
(jl (list (vec 400 826) (vec 372 834) (vec 350 842)) 2.6 0.98)
(jl (list (vec 478 744) (vec 508 766) (vec 524 788)) 3 0.99)
(jl (list (vec 408 842) (vec 426 862) (vec 446 876)) 2.8 1.0)

; ---- 14 rim light: moonlit edges ----------------------------------------------
(rl (list (vec 452 598) (vec 492 614) (vec 506 648)) 3.4 1.02)
(rl (list (vec 506 684) (vec 514 710) (vec 516 736)) 3 1.03)
(rl (list (vec 508 760) (vec 528 780) (vec 556 796)) 3.2 1.04)
(rl (list (vec 592 806) (vec 616 824) (vec 630 850)) 3 1.05)
(rl (list (vec 630 872) (vec 634 892) (vec 624 904)) 2.6 1.06)
(rl (list (vec 470 690) (vec 448 684) (vec 420 676)) 2.4 1.07)
(rl (list (vec 352 816) (vec 366 838) (vec 378 850)) 2.4 1.08)

; ---- 15 detail: stitching, sparks, cracks, secondary rims ----------------------
(jl (list (vec 446 606) (vec 430 618) (vec 418 636)) 1.8 1.09)
(jl (list (vec 436 660) (vec 452 666) (vec 470 668)) 1.6 1.1)
(dot 478 668 1.2 #ffffff 1.11)
(polyline-role interior joint 2 1.12 (vec 300 952) (vec 340 958))
(polyline-role interior joint 2 1.13 (vec 900 1010) (vec 950 1016) (vec 998 1008))
(wl (list (vec 344 612) (vec 372 612)) 2.2 1.14)
(wl (list (vec 872 480) (vec 884 470)) 2 1.15)

; ---- 16 atmosphere: cloud wisps (over moon) + drifting motes ------------------
(hl2 (list (vec 700 268) (vec 780 254) (vec 880 262) (vec 980 252) (vec 1060 266)) 9 0.74)
(hl2 (list (vec 640 330) (vec 760 318) (vec 900 328) (vec 1020 316) (vec 1100 330)) 7 0.76)
(hl2 (list (vec 60 210) (vec 200 196) (vec 340 208) (vec 470 194) (vec 600 206)) 6 0.78)
(hl2 (list (vec 100 420) (vec 260 408) (vec 430 418) (vec 600 404) (vec 760 416)) 10 0.8)
(hl2 (list (vec 820 424) (vec 950 414) (vec 1080 426)) 8 0.82)
(defn mot (i)
  (let ((x (* (hash i 31) 1160))
        (y (+ 500 (* (hash i 32) 880)))
        (r (+ 0.5 (* 1.0 (pow (hash i 33) 2)))))
    (if (> (hash i 34) 0.35)
      (dot x y r (alpha #aebfdd (+ 0.2 (* 0.4 (hash i 35)))) (+ 0.1 (* 0.05 (hash i 36))))
      nil)))
(map mot (range 0 70 1))
