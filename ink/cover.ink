; ============================================================================
;  SOLEMN 4D  —  NO. 01 · THE SENTINEL
;  An Ink program: fields -> distinctions -> quantized ink marks.
;  Colours are #RRGGBB[AA]. tau in [0,1] is the draw-on time of each mark,
;  so this same program is also the process animation.
; ============================================================================

; ---- backdrop field (gradient stops + additive halos) ---------------------
(def nil (list))
(def interior (quote interior))
(def contour (quote contour))
(def flat (quote flat))
(def hatch (quote hatch))
(def accent (quote accent))

(vgrad 0.00 #03060e  0.40 #070d1c  0.62 #0a1324  0.75 #101f36  1.00 #13243c)
(halo 648 505 440 #2a3a55 0.42)
(halo 500 1140 470 #16294a 0.30)

; ============================================================================
;  SKY: stars as deterministic point distinctions, moon as field + quantizer
; ============================================================================

(defn star (i)
  (let ((x (* (hash i 11) W))
        (y (* (pow (hash i 12) 1.35) 1010))
        (dx (- x 648))
        (dy (- y 505))
        (d2 (+ (* dx dx) (* dy dy))))
    (if (> d2 93636)
      (if (if (> y 960) (< (hash i 16) 0.4) 1)
        (let ((r (+ 0.55 (* 1.45 (pow (hash i 13) 3))))
              (b (+ 0.42 (* 0.55 (hash i 14))))
              (tau (+ 0.004 (* 0.085 (hash i 15)))))
          (do
            (dot x y r (alpha #dfe9ff b) tau)
            (if (> r 1.35) (glint x y (* r 4.2) 0 (alpha #dfe9ff 0.55) tau) nil)))
        nil)
      nil)))

(map star (range 0 190 1))

; ---- moon disc, craters, Ben-Day halftone of the lit sphere ---------------
(def moon (circle 648 505 290))
(fill moon #f2e7cc 2.0 0.035 350 208 950 804)

(defn crater (cx cy r tau)
  (fill (circle cx cy r) #e4d6b6 1.4 tau (- cx r 4) (- cy r 4) (+ cx r 4) (+ cy r 4)))

(crater 694 412 44 0.065)
(crater 766 540 28 0.069)
(crater 612 588 34 0.073)
(crater 702 652 22 0.077)
(crater 594 446 18 0.081)
(crater 828 470 16 0.085)
(crater 655 720 20 0.089)
(crater 540 610 24 0.093)
(crater 742 388 14 0.097)

; 3D sphere normal from the disc; Lambert lit from upper-left-front; dot area
; proportional to shade -> classic halftone shadow on the lower right limb.
(halftone-sphere 648 505 290 -0.5947 -0.6357 0.4922 0.40 0.95 9.0 4.3 #c2ab80 0.09 0.10)

; ---- cloud bands as smooth fields, with top rims from the normal ----------
(def ca (smooth 12.0
  (ellipse 540 702 150 6.5 0.0)
  (ellipse 668 708 86 5.2 0.0)
  (ellipse 458 696 62 5.0 0.0)
  (ellipse 740 716 38 4.2 0.0)))
(fill ca #1a2b47d9 1.8 0.13 340 678 810 732)
(rim ca 0.12 -0.99 0.9 0.50 0.06 1.8 340 678 810 732  0.62 #4c668fab 1.4)

(def cb (smooth 16.0
  (ellipse 150 830 150 9.0 0.0)
  (ellipse 280 822 96 7.0 0.0)
  (ellipse 40 842 80 8.0 0.0)
  (ellipse 86 818 50 5.5 0.0)))
(fill cb #162641cc 1.8 0.14 -20 800 400 866)
(rim cb 0.12 -0.99 0.9 0.52 0.06 1.8 -20 800 400 866  0.62 #4c668f99 1.4)

(def cc (smooth 14.0
  (ellipse 860 852 130 6.5 0.0)
  (ellipse 940 844 74 5.0 0.0)
  (ellipse 790 860 54 4.5 0.0)))
(fill cc #162641cc 1.8 0.15 700 826 1010 878)
(rim cc 0.12 -0.99 0.9 0.54 0.06 1.8 700 826 1010 878  0.62 #4c668f99 1.4)

; ============================================================================
;  CITY: silhouettes behind the figure. A pagoda tower rises into the moon.
; ============================================================================

(def sky-back  #0e1b30)
(def sky-front #070d18)
(def win-warm  #fac457)
(def win-hot   #ffe69e)

(defn solid (x0 y0 x1 y1 col tau step)
  (fill (rect x0 y0 x1 y1) col step tau (- x0 3) (- y0 3) (+ x1 3) (+ y1 3)))

; distant row
(solid 100 1010 190 1300 sky-back 0.158 4.0)
(solid 520 1006 604 1300 sky-back 0.159 4.0)
(solid 884 1000 968 1300 sky-back 0.160 4.0)
(solid 288 1018 332 1300 sky-back 0.161 4.0)
(solid 700 1014 730 1300 sky-back 0.162 4.0)

; ---- pagoda ----------------------------------------------------------------
(defn roof (cx top bw rw col tau)
  (fill (poly
          cx top
          (+ cx (* rw 0.58)) (+ top 9)
          (+ cx rw) (+ top 5)
          (+ cx (* rw 0.88)) (+ top 17)
          (+ cx (* bw 0.5) 4) (+ top 22)
          (- cx (* bw 0.5) 4) (+ top 22)
          (- cx (* rw 0.88)) (+ top 17)
          (- cx rw) (+ top 5)
          (- cx (* rw 0.58)) (+ top 9))
        col 1.6 tau (- cx rw 5) (- top 3) (+ cx rw 5) (+ top 26)))

(def px 864)
(solid (- px 31) 1124 (+ px 31) 1300 sky-front 0.162 3.0)
(roof px 1048 94 71 sky-front 0.164)
(solid (- px 47) 1068 (+ px 47) 1126 sky-front 0.164 3.0)
(roof px 996 80 64 sky-front 0.164)
(solid (- px 40) 1016 (+ px 40) 1064 sky-front 0.164 3.0)
(roof px 946 66 57 sky-front 0.164)
(solid (- px 33) 966 (+ px 33) 1008 sky-front 0.164 3.0)
(roof px 900 54 51 sky-front 0.164)
(solid (- px 27) 920 (+ px 27) 956 sky-front 0.164 3.0)
(roof px 858 42 45 sky-front 0.164)
(solid (- px 21) 878 (+ px 21) 908 sky-front 0.164 3.0)
; spire + rings
(stroke sky-front 5.0 0.05 0.65 0.166 864 768 864 862)
(solid 858 834 870 836.6 sky-front 0.166 1.0)
(solid 859.5 820 868.5 822.6 sky-front 0.166 1.0)
(solid 860.8 808 867.2 810.6 sky-front 0.166 1.0)
; pagoda lights
(solid (- px 3.2) 1090 (+ px 3.2) 1102 win-warm 0.235 1.0)
(solid (- px 6.2) 1054 (+ px 0.2) 1063 win-warm 0.247 1.0)
(solid (+ px 1.8) 1004 (+ px 8.2) 1013 win-warm 0.259 1.0)
(solid (- px 5.2) 950 (+ px 1.2) 959 win-warm 0.271 1.0)
(solid (- px 1.2) 902 (+ px 5.2) 911 win-warm 0.283 1.0)

; ---- front skyline ---------------------------------------------------------
(defn mod2 (n) (- n (* 2 (floor (/ n 2)))))

(defn windows (bi x0 x1 top)
  (let ((cols (floor (/ (- x1 x0 16) 10.5)))
        (rows (floor (/ (- 1148 top 12) 15))))
    (map (fn (ci)
      (map (fn (rj)
        (let ((x (+ x0 8 (* ci 10.5)))
              (y (+ top 12 (* rj 15))))
          (if (if (if (> x 820) (< x 908) 0) (if (< y 1140) 1 0) 0)
            nil
            (let ((id (+ (* bi 7919) (* ci 131) (* rj 104729)))
                  (h1 (hash id 101)))
              (if (< h1 0.20)
                (let ((h2 (hash id 202))
                      (col (if (> h2 0.82) #ffe69e (alpha #fac457 (+ 0.50 (* 0.42 h2)))))
                      (tau (+ 0.205 (* 0.10 h2))))
                  (fill (rect x y (+ x 4.2) (+ y 6.4)) col 0.8 tau (- x 1) (- y 1) (+ x 5.2) (+ y 7.4)))
                nil)))))
        (range 0 (+ rows 1) 1)))
      (range 0 (+ cols 1) 1))))

(defn bldg (bi x0 x1 top)
  (do
    (solid x0 top x1 1300 sky-front 0.172 4.0)
    (windows bi x0 x1 top)))

(bldg  0    0 62 1084)
(bldg  1   56 122 1050)
(bldg  2  118 158 1072)
(bldg  3  152 232 1018)
(bldg  4  226 268 1060)
(bldg  5  262 350 1044)
(bldg  6  344 392 1088)
(bldg  7  386 470 1066)
(bldg  8  464 520 1030)
(bldg  9  514 590 1058)
(bldg 10  584 640 1090)
(bldg 11  634 700 1046)
(bldg 12  694 742 1074)
(bldg 13  736 806 1020)
(bldg 14  800 856 1062)
(bldg 15  850 902 1040)
(bldg 16  896 948 1070)
(bldg 17  942 1000 1048)

; rooftop boxes and antennas
(solid 160 1006 194 1020 sky-front 0.170 2.0)
(solid 470 1018 502 1032 sky-front 0.170 2.0)
(solid 742 1008 770 1022 sky-front 0.170 2.0)
(solid 654 1036 680 1048 sky-front 0.170 2.0)
(solid  86 1040 112 1052 sky-front 0.170 2.0)
(solid 306 1034 330 1046 sky-front 0.170 2.0)
(solid 146.6 986 149.4 1020 sky-front 0.170 1.0)
(solid 466.6 998 469.4 1032 sky-front 0.170 1.0)
(solid 738.6 988 741.4 1022 sky-front 0.170 1.0)
(solid 944.6 1022 947.4 1050 sky-front 0.170 1.0)
(solid 674.6 1024 677.4 1048 sky-front 0.170 1.0)
(solid 144.5 986 151.5 987.8 sky-front 0.170 1.0)
(solid 464.5 998 471.5 999.8 sky-front 0.170 1.0)
(solid 736.5 988 743.5 989.8 sky-front 0.170 1.0)

; ============================================================================
;  ROOFTOP LEDGE (foreground architecture)
; ============================================================================
(solid -10 1215 1010 1510 #070914 0.165 4.0)

; horizontal stone courses
(map (fn (row)
  (let ((y (+ 1239 (* row 34)))
        (tau (+ 0.32 (* 0.05 (/ row 9)))))
    (stroke-role interior #172133d0 2.0 0.02 0.02 tau 0 y W y)))
  (range 0 8 1))

; staggered vertical joints
(defn joints (row)
  (let ((y (+ 1239 (* row 34)))
        (y1 (max 1215 (- y 34)))
        (off (if (= (mod2 row) 0) 18 66))
        (tau (+ 0.324 (* 0.05 (/ row 9)))))
    (map (fn (cj)
      (let ((x (+ off (* cj 92) (* (- (hash (+ (* row 131) cj) 909) 0.5) 6))))
        (stroke-role interior #172133a6 1.8 0.05 0.05 tau x y1 x y)))
      (range 0 11 1))))

(map joints (range 0 8 1))

; rim light along the ledge top
(stroke #d1c29b 2.8 0.05 0.05 0.30 10 1215.5 500 1215.5 990 1215.5)
(stroke-role interior #172133e6 2.0 0.04 0.04 0.305 10 1220 500 1220 990 1220)

; ============================================================================
;  THE SENTINEL — one silhouette field; all ink below is extracted from it
; ============================================================================

(def fig-black  #07090f)
(def hat-base   #151c30)
(def hat-hi     #5c709e)
(def hat-dk     #080b13)
(def cloak-hi   #263862f2)
(def cloak-hi2  #546fa3eb)
(def rim-col    #f6e6b6)
(def rim-dim    #8aa8d1eb)
(def scarf      #c2202e)
(def scarf-dk   #650c16)
(def scarf-hi   #fb6b5cf2)
(def eye        #ffd66b)
(def steel      #dee6f1)
(def steel-dk   #455473)
(def hilt-col   #0e121d)
(def hilt-wrap  #6b80ade6)
(def face-wrap  #405480)

; ---- the figure field = smooth union of cloak, coat, limbs -----------------
(def cloak
  (union
    (blob 6
      366 596  306 616  250 640  196 682  150 736  118 800  100 864  104 918
      140 918  168 952  214 968  256 1010  300 1048  340 1052  352 980
      350 880  354 760  370 660)
    (poly 232 650  176 642   64 704  96 742  150 738  190 700)
    (poly 162 922   50 974   98 934  140 916)))

(def coat
  (union
    (smooth 28.0
      (ellipse 450 640 118 72 0)
      (ellipse 368 650 42 48 8.6)
      (ellipse 536 646 42 48 -11.5))
    (smooth 20.0
      (taper 452 690 450 900 96 98)
      (taper 450 880 444 1020 100 112))
    (poly 340 1002  562 1002  604 1082  578 1098  548 1130  514 1104  486 1128
          452 1104  420 1126  388 1102  350 1118  318 1090  296 1044)))

(def limbs
  (union
    (smooth 16.0
      (taper 372 632 306 792 30 22)
      (taper 306 792 388 908 22 16)
      (circle 394 914 17))
    (smooth 16.0
      (taper 550 636 612 774 31 24)
      (taper 612 774 634 914 24 35)
      (circle 636 946 15))
    (smooth 8.0
      (taper 412 1070 402 1180 25 17)
      (circle 403 1197 17)
      (taper 403 1200 368 1204 15 9)
      (taper 486 1070 499 1180 25 17)
      (circle 499 1197 17)
      (taper 499 1200 540 1204 15 9))
    (smooth 8.0
      (taper 450 606 448 670 25 31)
      (ellipse 447 592 34 44 0))))

(def fig (smooth 7.0 coat cloak limbs))

; ---- conical straw hat (kasa) ----------------------------------------------
(def hat
  (poly 446 414  312 562  325 571  340 579  358 586  378 591  398 594  422 596
        447 597  472 597  497 595  522 592  544 586  564 579  578 572  588 566))

; ---- crimson scarf: wrap + two wind-streaming ribbons ----------------------
(def scarf-wrap
  (smooth 9.0
    (taper 406 636 500 640 15 13)
    (ellipse 452 642 52 20 2.9)
    (circle 410 648 18)
    (circle 490 646 15)))

(def scarf-tail1
  (ribbon 5 5.0
    416 634 19   382 612 18   336 628 15   286 596 12.5
    228 618 9.5  170 592 6.5  118 610 4.2   78 590 1.3))

(def scarf-tail2
  (ribbon 5 5.0
    412 652 18   368 678 16   322 672 13.5  270 710 10.5
    212 692 8.0  152 728 5.2   96 716 2.6    56 742 0.9))

; ---- katana: blade, hilt, guard as fields ----------------------------------
(def blade
  (ribbon 5 2.0
    646 960 6.8  672 1024 6.4  706 1092 6.0  742 1154 5.0  776 1200 3.6  792 1220 1.1))
(def hilt
  (ribbon 3 2.0 630 904 6.2  633 918 7.2  638 938 7.6  644 953 7.8))
(def guard (ellipse 643 954 23 8.5 39.0))

; ---- paint order: fills first, then extracted light and folds --------------
(fill fig fig-black 1.6 0.26 40 398 820 1228)

(fill scarf-tail2 scarf 2.0 0.28 40 560 440 770)
(fill scarf-tail1 scarf 2.0 0.29 40 560 440 680)
(fill scarf-wrap  scarf 1.6 0.31 360 600 540 690)

(fill hilt  hilt-col 1.2 0.30 610 888 662 968)
(fill blade steel    1.4 0.32 630 945 805 1224)
(fill guard hilt-col 1.0 0.33 612 936 676 972)

(fill hat hat-base 1.6 0.34 290 396 612 610)

; moon/sky rim light: quantized normal . light along the silhouette
(rim fig 0.50 -0.86 1.5 0.40 0.22 2.0 40 398 820 1228
     0.74 #f6e6b6 3.1
     0.44 #8aa8d1eb 2.1)
(rim hat 0.50 -0.86 1.4 0.40 0.06 1.6 290 396 612 610
     0.80 #f6e6b6 3.0
     0.52 #8aa8d1eb 1.8)

; eyes under the brim
(fill (poly 418 602 439 606 437 612 423 611) eye 0.8 0.40 414 598 444 616)
(fill (poly 476 602 455 606 457 612 471 611) eye 0.8 0.40 452 598 480 616)
(dot 436 607.5 1.35 #fffae6 0.41)
(dot 458 607.5 1.35 #fffae6 0.41)

; cloth-wrap folds across the mask
(stroke-role interior #405480a6 1.6 0.28 0.32 0.45 424 614 446 622 468 612)
(stroke-role interior #40548080 1.3 0.30 0.30 0.46 469 612 474 621 471 630)

; ---- scarf folds ------------------------------------------------------------
(stroke scarf-hi 2.6 0.20 0.32 0.50 404 626 374 602 334 618 284 586 228 607 172 581 121 599 86 579)
(stroke scarf-dk 3.4 0.20 0.32 0.52 404 640 374 620 334 637 284 606 228 627 171 601 122 618 91 593)
(stroke scarf-hi 2.4 0.20 0.32 0.53 400 642 366 664 322 660 270 699 211 680 152 716 99 704 67 729)
(stroke scarf-dk 3.2 0.22 0.32 0.55 401 654 366 679 322 674 270 713 213 697 152 733 95 722 61 750)
(stroke scarf-dk 2.8 0.25 0.32 0.47 416 648 436 655 460 655 486 646)
(stroke scarf-hi 2.0 0.25 0.32 0.49 422 632 446 638 478 632)
(stroke scarf-dk 2.0 0.25 0.32 0.50 430 660 452 663 470 658)

; ---- cloak & coat fold highlights (moonlit fabric ridges) ------------------
(defn fold (col width pts tau)
  (stroke col width 0.26 0.36 tau pts))

(fold cloak-hi2 3.0 (curve 3 344 650 296 680 246 716 200 760 166 808 146 856) 0.545)
(fold cloak-hi  2.6 (curve 3 350 716 306 756 270 800 244 850 230 900) 0.565)
(fold cloak-hi  2.4 (curve 3 356 806 334 872 322 934 316 986) 0.585)
(fold cloak-hi  2.0 (curve 3 344 962 298 1000 250 982 214 958) 0.60)
(fold cloak-hi  2.0 (curve 3 356 668 330 720 318 776) 0.61)
(fold cloak-hi  2.6 (curve 3 398 812 386 886 372 958 358 1034 350 1080) 0.625)
(fold cloak-hi  2.8 (curve 3 468 824 472 906 484 986 500 1058 510 1100) 0.64)
(fold cloak-hi  2.4 (curve 3 524 828 542 902 562 974 584 1046 596 1074) 0.655)
(fold cloak-hi2 2.6 (curve 3 560 650 590 716 610 770 622 820) 0.57)
(fold cloak-hi  2.2 (curve 3 616 862 630 892 646 918) 0.63)
(fold cloak-hi  2.0 (curve 3 360 660 336 716 316 768) 0.59)
(fold cloak-hi  1.8 (curve 3 328 816 354 858 380 894) 0.60)
(fold cloak-hi2 2.0 (curve 3 438 960 434 1010 428 1066) 0.665)

; drapery: radial pleat hatch from the shoulder, clipped to the cloak field
(radial-hatch cloak 420 646 2.00 3.30 20 0.30 0.97 1.4 #26386280 0.10 0.18 0.56 0.66 interior)

; ---- hat: radial straw hatch clipped to the cone field, brim band, slopes ---
(radial-hatch hat 446 416 0.84 2.29 19 0.30 0.93 1.2 #5c709e6b 0.16 0.22 0.60 0.72 interior)
(radial-hatch hat 446 416 0.84 2.29  7 0.30 0.93 1.6 #5c709e9e 0.16 0.22 0.60 0.72 interior)
(stroke hat-dk 3.2 0.08 0.12 0.56
        324.7 548.1 357.3 566.2 402.5 577.1 446.9 579.8 494.9 577.1 541.9 567.1 574.5 551.8)
(stroke-role contour #8aa8d1d9 2.4 0.25 0.35 0.47 437 432 398 474 360 516 334 546)
(stroke-role contour #f6e6b6f2 2.0 0.30 0.40 0.46 442 424 426 444)

; ---- katana details ----------------------------------------------------------
(map (fn (i)
  (let ((t (+ 0.12 (* 0.76 (/ i 7.0))))
        (cx (+ 630 (* 13 t)))
        (cy (+ 906 (* 45 t)))
        (ux 0.9607)
        (uy -0.2775)
        (tau (+ 0.60 (* 0.05 (/ i 7.0)))))
    (stroke-role interior hilt-wrap 1.6 0.2 0.2 tau
      (- cx (* ux 7)) (- cy (* uy 7)) (+ cx (* ux 7)) (+ cy (* uy 7)))))
  (range 0 8 1))

(stroke-role contour #455473d9 1.8 0.10 0.30 0.62 652 966 679 1029 713 1095 748 1156 779 1201 793 1219)
(stroke-role contour #fffffff2 2.0 0.15 0.30 0.64 651 964 676 1026 709 1092 744 1153 775 1197 789 1215)
(stroke-role contour #f6e6b6d9 1.8 0.25 0.30 0.66 624 949 641 943 661 951)

; ---- star glints on the steel ------------------------------------------------
(glint 733 1136 15 0.35 #fffffff2 0.82)
(glint 787 1211 9 1.06 #fffffff2 0.84)

; ---- wind-blown crimson flecks off the scarf ---------------------------------
(dot 52 566 2.6 #c2202ee6 0.86)
(dot 84 548 1.8 #c2202ee6 0.88)
(dot 34 626 1.6 #c2202ee6 0.85)
(dot 118 566 1.4 #c2202ee6 0.87)
(dot 44 770 2.0 #c2202ee6 0.86)
(dot 72 786 1.2 #c2202ee6 0.89)
(dot 26 700 1.2 #c2202ee6 0.84)
