; K-07 "LIGHTHOUSE UNIT" - original robot line-art plate, v2.
; 1190 x 1400. Standing 3/4, viewer-right arm raised in a wave, light upper-left.
; Rules learned from v1: layer order is role-major (Flat < Construction < Hatch <
; Interior < Contour < Accent), so every overlap is resolved in geometry; joints
; are hinges narrower than the limb, accent blacks are bands on the limbs, and
; hands/feet are real closed shapes.

; ---- helpers ---------------------------------------------------------------
(def ink #15161a)
(def paper #fbf9f2)
(def red #cf4531)
(def pale #c3c6cd)

(defn oc (w tau pts) (stroke-closed-role contour ink w tau pts))
(defn ol (w tau pts) (stroke-role contour ink w 0.55 0.55 tau pts))
(defn ic (w tau pts) (stroke-closed-role interior ink w tau pts))
(defn il (w tau pts) (stroke-role interior ink w 0.6 0.6 tau pts))
(defn pl (w tau pts) (polyline-role interior ink w tau pts))
(defn blk (tau pts) (fill-poly ink tau pts))
(defn fng (w tau pts) (stroke-role contour ink w 0.95 0.88 tau pts))
; cross-section cap of a cylinder
(defn cap (x y r squash ang tau) (ic 2.6 tau (ring x y r (* r squash) ang 40)))
; limb: two side lines + a cap at each end
(defn limb (x0 y0 x1 y1 r0 r1 tau)
  (let ((dx (- x1 x0))
        (dy (- y1 y0))
        (L (max 1 (sqrt (+ (* dx dx) (* dy dy)))))
        (nx (/ (- dy) L))
        (ny (/ dx L))
        (ang (+ 90 (* 57.2958 (atan2 dy dx)))))
    (do
      (stroke-role contour ink 4.4 0.6 0.5 tau
        (vec (+ x0 (* nx r0)) (+ y0 (* ny r0)))
        (vec (+ x1 (* nx r1)) (+ y1 (* ny r1))))
      (stroke-role contour ink 4.4 0.6 0.5 (+ tau 0.002)
        (vec (- x0 (* nx r0)) (- y0 (* ny r0)))
        (vec (- x1 (* nx r1)) (- y1 (* ny r1))))
      (cap x0 y0 r0 0.30 ang (+ tau 0.004))
      (cap x1 y1 r1 0.30 ang (+ tau 0.006)))))
; black band across a limb between axis fractions f0..f1
(defn band (x0 y0 x1 y1 r0 r1 f0 f1 tau)
  (let ((dx (- x1 x0))
        (dy (- y1 y0))
        (L (max 1 (sqrt (+ (* dx dx) (* dy dy)))))
        (nx (/ (- dy) L))
        (ny (/ dx L))
        (ax (+ x0 (* dx f0)))
        (ay (+ y0 (* dy f0)))
        (bx (+ x0 (* dx f1)))
        (by (+ y0 (* dy f1)))
        (ra (+ r0 (* (- r1 r0) f0)))
        (rb (+ r0 (* (- r1 r0) f1))))
    (fill-poly ink tau
      (list
        (vec (+ ax (* nx ra)) (+ ay (* ny ra)))
        (vec (+ bx (* nx rb)) (+ by (* ny rb)))
        (vec (- bx (* nx rb)) (- by (* ny rb)))
        (vec (- ax (* nx ra)) (- ay (* ny ra)))))))

; ---- 01 paper --------------------------------------------------------------
(vgrad 0.00 #fdfcf9  0.55 #fbf9f2  1.00 #f2ecdf)

; ---- 02 construction (very light, under everything) ------------------------
(stroke-closed-role construction pale 1.3 0.005 (ring 588 300 144 144 0 44))
(stroke-role construction pale 1.1 0.5 0.5 0.006 (vec 588 440) (vec 588 720))
(stroke-role construction pale 1.1 0.5 0.5 0.007 (vec 404 548) (vec 772 548))
(stroke-role construction pale 1.1 0.5 0.5 0.008 (vec 474 720) (vec 702 720))
(stroke-role construction pale 1.1 0.5 0.5 0.009 (vec 500 846) (vec 492 1222))
(stroke-role construction pale 1.1 0.5 0.5 0.01 (vec 676 846) (vec 684 1222))

; ---- 03 ground: cast shadow ------------------------------------------------
(hatch-ink (ellipse 596 1342 356 34 0) 240 1308 952 1376 22 10 1.8 (alpha ink 0.9) hatch 0.012)
(fill-poly (alpha ink 0.20) 0.014 (ring 596 1344 300 22 0 44))
(hatch-ink (ellipse 596 1350 220 14 0) 376 1336 816 1364 18 7 1.6 (alpha ink 0.95) hatch 0.016)

; ---- 04 hatching: shadow sides ---------------------------------------------
; helmet: lower-right rim, clipped outside the face zone
(hatch-ink (sub (sub (circle 588 300 134) (circle 512 254 134)) (ellipse 600 326 100 88 -4)) 448 160 728 440 60 8 1.6 (alpha ink 0.92) hatch 0.02)
; under the collar, cast onto the chest top
(hatch-ink (poly 548 514 660 514 672 534 536 534) 536 514 672 534 46 7 1.4 (alpha ink 0.85) hatch 0.022)
; chest: under-pec shadow band
(hatch-ink (poly 504 662 694 648 702 676 588 694 484 676) 484 648 702 694 24 7 1.5 (alpha ink 0.9) hatch 0.024)
; pelvis: under-crotch
(hatch-ink (poly 560 842 620 842 612 878 566 878) 560 842 620 878 52 7 1.5 (alpha ink 0.9) hatch 0.028)
; inner edge of the left thigh
(hatch-ink (poly 530 880 546 880 544 1018 532 1018) 530 880 546 1018 62 7 1.4 (alpha ink 0.88) hatch 0.032)
; outer edge of the right thigh
(hatch-ink (poly 709 880 725 880 719 1018 703 1018) 701 880 727 1018 62 7 1.4 (alpha ink 0.88) hatch 0.036)
; right edges of both shins
(hatch-ink (poly 520 1082 537 1082 533 1196 517 1196) 517 1082 539 1196 68 7 1.4 (alpha ink 0.88) hatch 0.04)
(hatch-ink (poly 704 1082 721 1082 717 1196 701 1196) 699 1082 723 1196 68 7 1.4 (alpha ink 0.88) hatch 0.044)
; under the raised forearm, inner side
(hatch-ink (poly 856 360 888 348 900 424 868 436) 856 348 900 436 48 6 1.3 (alpha ink 0.85) hatch 0.048)

; ---- 05 black masses -------------------------------------------------------
; antenna
(fill-poly ink 0.10 (list (vec 498 170) (vec 528 164) (vec 533 182) (vec 503 188)))
; neck band
(fill-poly ink 0.104 (list (vec 548 436) (vec 628 436) (vec 628 464) (vec 548 464)))
; collar band
(fill-poly ink 0.108 (list (vec 508 486) (vec 668 486) (vec 680 506) (vec 496 506)))
; chest port core
(fill-poly ink 0.112 (ring 506 556 8 8 0 24))
; belt
(fill-poly ink 0.116 (list (vec 462 678) (vec 714 678) (vec 708 718) (vec 468 718)))
; limb bands (top socket, elbow/wrist, hip, knee, ankle)
(band 402 566 366 712 42 34 0.0 0.16 0.12)
(band 774 566 852 436 42 34 0.0 0.16 0.122)
(band 366 716 392 848 36 30 0.80 0.93 0.124)
(band 860 424 914 294 36 30 0.80 0.93 0.126)
(band 500 846 496 1040 50 40 0.02 0.15 0.128)
(band 676 846 680 1040 50 40 0.02 0.15 0.13)
(band 496 1056 492 1222 40 34 0.82 0.95 0.132)
(band 680 1056 684 1222 40 34 0.82 0.95 0.134)
; hip sockets
(fill-poly ink 0.136 (ring 500 848 26 26 0 32))
(fill-poly ink 0.138 (ring 676 848 26 26 0 32))
; elbow hinges
(fill-poly ink 0.14 (ring 368 714 30 30 0 32))
(fill-poly ink 0.142 (ring 854 422 30 30 0 32))
; knee hinges
(fill-poly ink 0.144 (ring 496 1050 30 30 0 32))
(fill-poly ink 0.146 (ring 680 1050 30 30 0 32))
; boot soles
(fill-poly ink 0.148 (list (vec 424 1304) (vec 580 1304) (vec 574 1332) (vec 430 1332)))
(fill-poly ink 0.15 (list (vec 596 1304) (vec 752 1304) (vec 746 1332) (vec 602 1332)))

; ---- 06 neck + collar ------------------------------------------------------
(il 4.2 0.16 (list (vec 548 424) (vec 548 472)))
(il 4.2 0.162 (list (vec 628 424) (vec 628 472)))
(pl 4.4 0.164 (list (vec 514 472) (vec 662 472) (vec 694 512) (vec 482 512) (vec 514 472)))

; ---- 07 head ---------------------------------------------------------------
(oc 7 0.17 (ring 588 300 140 140 0 64))
; visor seam hugging the left rim
(il 3.6 0.172 (list (vec 468 246) (vec 454 300) (vec 468 354) (vec 498 394)))
; eyebrows
(il 7 0.174 (list (vec 518 262) (vec 552 252) (vec 584 254)))
(il 6.5 0.176 (list (vec 632 256) (vec 662 254) (vec 692 264)))
; eye rims + pupils
(oc 4.2 0.178 (ring 552 308 31 31 0 40))
(oc 4.2 0.18 (ring 656 316 29 29 0 40))
(fill-poly ink 0.182 (ring 556 311 13 13 0 32))
(fill-poly ink 0.184 (ring 660 319 12 12 0 32))
; mouth grille
(pl 4 0.188 (list (vec 552 370) (vec 668 370) (vec 668 402) (vec 552 402) (vec 552 370)))
(pl 3 0.19 (list (vec 580 374) (vec 580 398)))
(pl 3 0.192 (list (vec 604 374) (vec 604 398)))
(pl 3 0.194 (list (vec 628 374) (vec 628 398)))
(pl 3 0.196 (list (vec 652 374) (vec 652 398)))
; ear disc
(oc 5 0.198 (ring 444 300 34 34 0 44))
(ic 3 0.20 (ring 444 300 22 22 0 36))
(fill-poly ink 0.202 (ring 444 300 10 10 0 28))
; antenna rod + ball
(ol 5 0.204 (list (vec 512 170) (vec 486 84)))
(oc 3.6 0.206 (ring 486 84 14 14 0 32))
(fill-poly ink 0.208 (ring 486 84 8 8 0 24))

; ---- 08 torso --------------------------------------------------------------
(oc 6 0.22 (curve-closed 10 446 520 588 504 730 520 716 676 588 692 460 676))
; center seam
(il 3 0.222 (list (vec 588 514) (vec 588 686)))
; pectoral lines
(il 3 0.224 (list (vec 456 592) (vec 520 602) (vec 584 594)))
(il 3 0.226 (list (vec 592 594) (vec 640 602) (vec 722 590)))
; chest port (red status light)
(ic 4 0.228 (ring 506 556 25 25 0 36))
(ic 3 0.23 (ring 506 556 15 15 0 32))
(dot 506 556 7 red 0.232)
(dot 504 554 2.2 #ffd9d2 0.234)
; vents
(pl 3.6 0.236 (list (vec 630 562) (vec 702 556)))
(pl 3.6 0.238 (list (vec 630 580) (vec 704 574)))
(pl 3.6 0.24 (list (vec 630 598) (vec 704 592)))
; bolts
(dot 470 536 3 ink 0.242)
(dot 708 534 3 ink 0.244)
(dot 474 660 3 ink 0.246)
(dot 700 664 3 ink 0.248)
; buckle
(fill-poly paper 0.25 (list (vec 560 686) (vec 616 686) (vec 614 710) (vec 562 710)))
(pl 3 0.252 (list (vec 560 686) (vec 616 686) (vec 614 710) (vec 562 710) (vec 560 686)))
(dot 574 698 2.4 ink 0.254)
(dot 602 698 2.4 ink 0.256)

; ---- 09 pelvis -------------------------------------------------------------
(oc 6 0.26 (curve-closed 10 474 724 588 716 702 724 692 816 644 848 588 854 532 848 484 816))
(il 3 0.262 (list (vec 588 736) (vec 588 822)))
(pl 3 0.264 (list (vec 562 838) (vec 588 858) (vec 614 838)))

; ---- 10 legs ---------------------------------------------------------------
(limb 500 846 496 1040 50 40 0.27)
(limb 676 846 680 1040 50 40 0.274)
(limb 496 1056 492 1222 40 34 0.278)
(limb 680 1056 684 1222 40 34 0.282)
; shin panel lines + rivets
(il 2.6 0.286 (list (vec 490 1086) (vec 488 1190)))
(il 2.6 0.288 (list (vec 674 1086) (vec 672 1190)))
(dot 478 1112 2.8 ink 0.29)
(dot 478 1150 2.8 ink 0.292)
(dot 694 1112 2.8 ink 0.294)
(dot 694 1150 2.8 ink 0.296)
; knee hinge inner ring
(ic 2.6 0.298 (ring 496 1050 18 18 0 30))
(ic 2.6 0.3 (ring 680 1050 18 18 0 30))
; boots
(oc 5.6 0.302 (curve-closed 9 466 1216 520 1208 566 1222 580 1258 586 1296 576 1326 512 1330 448 1324 426 1292 434 1252))
(oc 5.6 0.304 (curve-closed 9 608 1222 652 1208 706 1216 738 1252 746 1292 724 1324 660 1330 596 1326 586 1296 600 1258))
(il 2.8 0.306 (list (vec 444 1280) (vec 490 1268) (vec 540 1274) (vec 574 1292)))
(il 2.8 0.308 (list (vec 598 1292) (vec 632 1274) (vec 682 1268) (vec 728 1280)))
(pl 2.6 0.31 (list (vec 446 1250) (vec 470 1244) (vec 500 1244)))
(pl 2.6 0.312 (list (vec 672 1244) (vec 702 1244) (vec 726 1250)))

; ---- 11 arms ---------------------------------------------------------------
; pauldrons
(oc 5.6 0.32 (curve-closed 9 352 512 404 490 444 520 444 576 400 594 356 576))
(oc 5.6 0.322 (curve-closed 9 732 520 772 490 824 512 820 576 776 594 732 576))
(il 2.8 0.324 (list (vec 368 550) (vec 378 522) (vec 404 508) (vec 430 518)))
(il 2.8 0.326 (list (vec 804 550) (vec 794 522) (vec 768 508) (vec 742 518)))
; left arm (hanging, fist)
(limb 402 566 366 712 42 34 0.33)
(limb 366 716 392 848 36 30 0.334)
; left hand: fist
(oc 4.8 0.338 (curve-closed 8 372 862 420 856 442 890 436 926 400 942 372 930 358 900 362 876))
(pl 2.6 0.34 (list (vec 386 866) (vec 390 932)))
(pl 2.6 0.342 (list (vec 404 860) (vec 408 932)))
(pl 2.6 0.344 (list (vec 422 866) (vec 424 922)))
(fill-poly ink 0.346 (curve-closed 6 358 900 376 894 384 916 374 932 358 922))
; right arm (raised, waving)
(limb 774 566 852 436 42 34 0.35)
(limb 860 424 914 294 36 30 0.354)
; right hand: open palm, four chunky fingers + thumb
(oc 4.8 0.358 (curve-closed 8 914 270 942 240 980 244 1000 274 990 306 952 316 918 298))
(fng 20 0.36 (list (vec 940 250) (vec 936 208) (vec 926 166)))
(fng 20 0.362 (list (vec 954 244) (vec 954 198) (vec 950 152)))
(fng 19 0.364 (list (vec 968 244) (vec 976 202) (vec 982 162)))
(fng 18 0.366 (list (vec 982 252) (vec 998 218) (vec 1010 186)))
(fng 18 0.368 (list (vec 920 284) (vec 898 262) (vec 884 238)))
(dot 940 254 3 ink 0.37)
(dot 954 248 3 ink 0.372)
(dot 968 248 2.8 ink 0.374)
(dot 981 256 2.8 ink 0.376)
; shoulder-to-torso bracket bolts
(dot 446 546 3.2 ink 0.378)
(dot 730 546 3.2 ink 0.38)

; ---- 12 glints (paper-light on black) --------------------------------------
(dot 538 296 4 paper 0.42)
(dot 536 298 2 #ffffff 0.422)
(dot 644 306 3.6 paper 0.424)
(dot 642 308 1.8 #ffffff 0.426)
(dot 356 702 3.4 paper 0.428)
(dot 842 410 3.4 paper 0.43)
(dot 486 1038 3.6 paper 0.432)
(dot 670 1038 3.6 paper 0.434)
(dot 490 840 3 paper 0.436)
(dot 666 840 3 paper 0.438)
(dot 436 290 2.8 paper 0.44)
(dot 478 76 2.6 paper 0.442)
; helmet rim glint, upper-left
(ol 3 0.444 (list (vec 486 222) (vec 512 190) (vec 548 170)))
