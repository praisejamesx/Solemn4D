; ============================================================================
;  SOLEMN 4D — THE SENTINEL / RIG & CONSTRUCTION STUDY
;  One Ink program: rig parameters -> field masses -> derived contours
;  -> brush strokes -> accent.
; ============================================================================

; ---- backdrop: warm paper field -------------------------------------------
(vgrad 0.00 #f7f3ea  0.55 #f3eee4  1.00 #ece6da)

; ---- palette ---------------------------------------------------------------
(def ink #1a1a1e)
(def ink-soft (alpha #1a1a1e 0.88))
(def red #b43a2a)
(def red-deep #7c241a)
(def red-hi (alpha #e07962 0.85))
(def dark #24252b)
(def dark-hi (alpha #7d8494 0.85))
(def guide (alpha #3c688c 0.62))
(def guide-soft (alpha #3c688c 0.36))
(def guide-warm (alpha #a3543c 0.50))
(def guide-warm-soft (alpha #a3543c 0.30))
(def scar-col (alpha #9c3b2c 0.95))

; ---- stroke helpers ---------------------------------------------------------
(defn gl (pts w tau) (stroke-role construction guide w 0.18 0.18 tau pts))
(defn gn (pts w tau) (stroke-role construction guide-soft w 0.10 0.10 tau pts))
(defn gw (pts w tau) (stroke-role construction guide-warm w 0.20 0.20 tau pts))
(defn il (pts w tau) (stroke-role interior ink w 0.22 0.36 tau pts))
(defn cl (pts w tau) (stroke-role contour ink w 0.14 0.26 tau pts))
(defn gring (cx cy rx ry rot w tau)
  (stroke-closed-role construction guide-soft w tau (ring cx cy rx ry rot 40)))

; ============================================================================
;  MAIN FIGURE — 8.45 heads, contrapposto, one hand on hip
;  head unit H = 150, crown y = 250, sole y = 1517, axis x = 470
; ============================================================================

; ---- mass fields: the form --------------------------------------------------
(def headf (blob 8 470 258 508 274 526 320 522 358 506 384 486 398 470 402 454 398 434 384 418 358 414 320 432 274))
(def neckf (capsule 470 378 470 442 21))
(def ribf (blob 8 470 452 410 472 384 540 392 612 414 678 444 716 470 724 496 716 526 678 548 612 556 540 530 472))
(def waistf (ellipse 470 718 58 40 0))
(def pelvisf (blob 8 470 712 520 722 552 768 548 826 518 862 470 880 422 862 392 826 388 768 420 722))
(def trapL (taper 446 442 362 462 19 21))
(def trapR (taper 494 442 578 462 19 21))
(def delL (ellipse 350 470 30 44 -13))
(def delR (ellipse 590 470 30 44 13))
(def uaL (taper 350 456 300 678 29 22))
(def faL (taper 300 678 392 846 22 12.5))
(def hdL (taper 392 846 410 884 14 9))
(def uaR (taper 590 456 622 682 28 21))
(def faR (taper 622 682 634 872 21 12))
(def hdR (taper 634 872 642 935 14 9))
(def thL (taper 420 817 404 1187 42 27))
(def thumL (ellipse 413 1000 37 130 1.5))
(def shL (taper 404 1187 398 1487 27 13.5))
(def calfL (ellipse 402 1285 21 72 1))
(def thR (taper 520 817 548 1180 42 27))
(def thumR (ellipse 527 1000 37 130 -1.5))
(def shR (taper 548 1180 572 1475 27 13.5))
(def calfR (ellipse 559 1285 22 68 5))
(def ftL (taper 398 1488 368 1513 17 12))
(def ftR (taper 572 1476 611 1505 17 12))
(def bodyf (smooth 6 headf neckf ribf waistf pelvisf trapL trapR delL delR uaL faL hdL uaR faR hdR thL thumL shL calfL ftL thR thumR shR calfR ftR))

; ---- garment fields (points live in the same body field) --------------------
(def torsof (smooth 8 ribf waistf pelvisf))
(def topf (sub (inter torsof (rect 300 446 640 744)) (union (circle 470 436 46) (circle 350 462 44) (circle 590 462 44))))
(fill topf dark 2.0 0.190 360 430 580 760)

; ---- 01 proportion ruler ----------------------------------------------------
(defn tick (y len) (gn (list (vec (- 150 len) y) (vec (+ 150 len) y)) 2.4 0.008))
(gn (list (vec 150 250) (vec 150 1517)) 1.8 0.006)
(map (fn (k) (tick (+ 250 (* k 150)) (if (= (frac (/ k 2)) 0) 18 11))) (range 0 9 1))
(gn (list (vec 150 1517) (vec 292 1517)) 1.6 0.010)
(gn (list (vec 150 250) (vec 318 250)) 1.6 0.010)

; ---- 02 gesture & axes (warm) ----------------------------------------------
(gw (curve 10 470 286 466 420 468 560 474 730 482 880 452 1120 420 1320 398 1488) 3.4 0.020)
(gw (curve 8 346 452 420 443 470 446 520 443 594 452) 2.4 0.030)
(gw (curve 6 402 816 470 823 538 816) 2.2 0.034)
(gw (curve 6 470 442 468 540 466 660 468 750 470 862) 2.0 0.038)

; ---- 03 head & neck construction --------------------------------------------
(gring 470 325 59 69 -4 2.2 0.050)
(gn (curve 8 466 252 470 300 473 360 470 406) 2.0 0.054)
(gn (curve 6 412 338 470 335 528 332) 2.0 0.058)
(gn (curve 6 418 345 446 382 470 403) 1.8 0.060)
(gn (curve 6 522 345 494 382 470 403) 1.8 0.060)
(gring 410 342 7 15 8 1.8 0.062)
(gring 530 340 7 15 -8 1.8 0.062)
(gn (curve 5 449 384 448 416 449 446) 1.8 0.064)
(gn (curve 5 491 384 492 416 491 446) 1.8 0.064)
(gw (curve 5 470 392 470 420 470 448) 1.8 0.066)

; ---- 04 torso construction masses ------------------------------------------
(gring 470 568 88 108 -3 2.4 0.072)
(gring 470 720 58 44 0 2.0 0.074)
(gring 470 799 92 74 3 2.4 0.076)
(gn (curve 8 468 480 440 500 414 548 408 606) 1.8 0.078)
(gn (curve 8 472 480 500 500 526 548 532 606) 1.8 0.080)
(gn (curve 8 468 502 444 540 426 594 432 640) 1.6 0.082)
(gn (curve 8 472 502 496 540 514 594 508 640) 1.6 0.084)
(gn (curve 6 440 836 458 862 470 874 482 862 500 836) 1.8 0.086)

; ---- 05 limb construction (joints, axes, cross sections) --------------------
(gring 350 454 30 30 0 2.2 0.090)
(gring 590 454 30 30 0 2.2 0.092)
(gring 300 678 20 20 0 2.0 0.094)
(gring 622 682 20 20 0 2.0 0.096)
(gring 392 846 14 14 0 1.8 0.098)
(gring 634 872 14 14 0 1.8 0.100)
(gring 416 817 30 30 0 2.0 0.102)
(gring 524 817 30 30 0 2.0 0.104)
(gring 404 1187 24 24 0 2.0 0.106)
(gring 548 1180 24 24 0 2.0 0.108)
(gring 398 1487 16 16 0 1.8 0.110)
(gring 572 1475 16 16 0 1.8 0.112)
(gw (curve 8 350 454 322 566 300 678 340 762 392 846 402 868) 2.2 0.114)
(gw (curve 8 590 454 608 568 622 682 628 780 634 872 640 920) 2.2 0.116)
(gw (curve 8 416 817 408 1000 404 1187 401 1340 398 1487 388 1508) 2.2 0.118)
(gw (curve 8 524 817 536 1000 548 1180 560 1330 572 1475 592 1496) 2.2 0.120)
(gn (curve 4 280 664 300 680 316 690) 1.8 0.122)
(gn (curve 4 604 670 622 684 640 688) 1.8 0.124)
(gn (list (vec 372 1190) (vec 436 1184)) 1.8 0.126)
(gn (list (vec 514 1182) (vec 582 1178)) 1.8 0.128)
(gn (curve 6 322 482 284 570 272 674) 1.6 0.130)
(gn (curve 6 380 470 350 570 332 676) 1.6 0.132)
(gn (curve 6 320 690 356 770 396 834) 1.6 0.134)
(gn (curve 6 280 690 320 780 372 852) 1.6 0.136)
(gn (curve 6 562 482 596 574 604 680) 1.6 0.138)
(gn (curve 6 616 466 632 566 642 682) 1.6 0.140)
(gn (curve 6 606 696 614 790 622 870) 1.6 0.142)
(gn (curve 6 640 696 646 790 648 870) 1.6 0.144)
(gn (curve 6 378 900 366 1050 376 1180) 1.6 0.146)
(gn (curve 6 456 900 444 1050 434 1182) 1.6 0.148)
(gn (curve 6 490 900 504 1050 520 1176) 1.6 0.150)
(gn (curve 6 566 900 574 1046 574 1172) 1.6 0.152)

; ---- ground & cast shadow ---------------------------------------------------
(gn (list (vec 290 1522) (vec 690 1522)) 2.0 0.156)
(fill-shape (alpha #1a1a1e 0.07) 0.158 (ring 486 1524 170 13 0 36))

; ============================================================================
;  06 DERIVED SILHOUETTE — brush contour from the mass field
; ============================================================================
(contour-ink bodyf 268 232 712 1538 2.2 ink 3.3 contour 0.30)
(contour-ink topf 360 430 580 760 2.0 ink 2.6 contour 0.315)

; ============================================================================
;  07 INTERIOR LANDMARKS — ink strokes on the constructed form
; ============================================================================
(il (curve 8 448 390 451 420 460 450) 2.2 0.360)
(il (curve 8 492 390 489 420 480 450) 2.2 0.362)
(il (curve 8 461 460 426 466 392 464 366 460) 3.4 0.366)
(il (curve 8 479 460 514 466 548 464 574 460) 3.4 0.368)
(il (curve 5 470 470 470 520 471 584) 2.4 0.372)
(il (curve 8 468 618 448 634 420 630 398 606) 2.8 0.376)
(il (curve 8 472 618 492 634 520 630 542 606) 2.8 0.378)
(il (curve 8 462 662 467 676 470 706) 2.0 0.380)
(il (curve 6 465 744 470 750 476 744) 2.6 0.382)
(il (curve 8 402 802 424 828 452 848 466 856) 2.8 0.386)
(il (curve 8 538 802 516 828 488 848 474 856) 2.8 0.388)
; arms & hands
(il (curve 8 360 474 346 490 344 508 352 524) 2.4 0.392)
(il (curve 8 580 474 594 490 596 508 588 524) 2.4 0.394)
(il (curve 8 334 530 322 590 312 650) 2.2 0.396)
(il (curve 8 312 704 342 772 378 830) 2.0 0.398)
(il (curve 8 604 520 614 590 620 660) 2.4 0.400)
(il (curve 8 588 520 598 590 606 664) 2.0 0.402)
(il (curve 8 614 706 622 790 630 862) 2.2 0.404)
(il (curve 6 290 668 299 678 309 674) 2.2 0.406)
(il (curve 6 612 676 622 686 634 680) 2.2 0.408)
(il (curve 6 622 864 634 872 647 866) 2.2 0.410)
(il (curve 8 630 884 630 908 632 930) 2.2 0.412)
(il (curve 8 638 886 640 912 642 936) 2.2 0.414)
(il (curve 8 646 884 648 906 650 928) 2.2 0.416)
(il (curve 6 624 892 618 908 624 922) 2.4 0.418)
(il (curve 8 380 838 388 852 396 862) 2.8 0.420)
(il (curve 6 386 852 382 866 390 876) 2.6 0.422)
(il (curve 8 400 858 408 872 414 886) 2.6 0.424)
(il (curve 8 407 856 418 868 424 880) 2.4 0.426)
; legs & feet
(il (curve 8 452 884 438 986 428 1090 426 1168) 2.8 0.430)
(il (curve 8 488 884 504 988 520 1090 532 1164) 2.8 0.432)
(il (curve 8 426 930 420 1020 414 1108) 2.0 0.434)
(il (curve 8 536 930 544 1020 544 1108) 2.0 0.436)
(il (curve 8 388 1172 404 1160 422 1174) 2.6 0.440)
(il (curve 8 392 1202 406 1210 420 1198) 2.2 0.442)
(il (curve 8 532 1164 548 1154 566 1168) 2.6 0.444)
(il (curve 8 536 1196 550 1204 566 1192) 2.2 0.446)
(il (curve 8 403 1214 401 1320 398 1456) 2.4 0.450)
(il (curve 8 552 1208 560 1320 568 1446) 2.4 0.452)
(il (curve 6 388 1470 398 1478 410 1470) 2.2 0.454)
(il (curve 6 562 1460 572 1468 584 1458) 2.2 0.456)
(il (curve 8 400 1490 390 1500 380 1508) 2.4 0.458)
(il (curve 6 370 1506 378 1515 390 1516) 2.2 0.460)
(il (curve 8 574 1478 588 1489 600 1497) 2.4 0.462)
(il (curve 6 596 1496 606 1504 620 1502) 2.2 0.464)

; ============================================================================
;  08 FACE — closed lids, brows, nose, mouth, scar component
; ============================================================================
(il (curve 8 430 327 442 322 452 322 463 327) 3.8 0.480)
(il (curve 8 477 327 487 321 499 321 510 327) 3.8 0.482)
(il (curve 8 434 339 444 345 455 345 464 339) 3.4 0.486)
(il (curve 8 476 339 486 345 496 345 506 339) 3.4 0.488)
(cl (list (vec 434 339) (vec 428 335)) 2.2 0.490)
(cl (list (vec 506 339) (vec 513 336)) 2.2 0.490)
(il (curve 6 471 342 467 356 466 361 473 364) 2.2 0.494)
(il (curve 5 473 364 478 363 481 360) 2.0 0.496)
(il (curve 8 458 375 467 379 475 378 483 374) 3.0 0.500)
(il (curve 5 465 384 472 386 478 383) 1.8 0.502)

(defn scar (x y s)
  (do
    (stroke-role accent scar-col 3.0 0.22 0.34 0.506
      (curve 8 (- x (* 2 s)) (- y (* 16 s)) (- x (* 1 s)) (- y (* 8 s)) x y (+ x (* 3 s)) (+ y (* 12 s)) (+ x (* 4 s)) (+ y (* 16 s))))
    (stroke-role accent scar-col 2.4 0.30 0.30 0.508
      (list (vec (- x (* 5 s)) (- y (* 7 s))) (vec (+ x (* 5 s)) (- y (* 10 s)))))
    (stroke-role accent scar-col 2.2 0.30 0.30 0.510
      (list (vec (- x (* 3 s)) (+ y (* 5 s))) (vec (+ x (* 6 s)) (+ y (* 1 s)))))))
(scar 498 332 1.0)

; ============================================================================
;  09 HAIR, PONYTAIL, SASH — flat fills + brush outlines + accents
; ============================================================================
(def hairf (blob 8 406 326 400 296 414 262 446 242 486 236 520 248 542 272 548 302 538 326 528 314 514 300 498 296 482 304 466 294 448 302 432 314 420 332))
(fill hairf dark 2.0 0.200 380 222 570 352)
(contour-ink hairf 380 222 570 352 2.0 dark 3.0 contour 0.230)
(cl (curve 6 412 318 404 330 406 340) 2.0 0.234)
(cl (curve 6 542 306 550 318 548 334) 2.0 0.236)
(stroke-role interior dark-hi 2.0 0.25 0.35 0.240 (curve 8 438 270 462 256 496 254 514 262))
(stroke-role interior dark-hi 1.8 0.25 0.35 0.242 (curve 8 430 290 460 272 496 268 520 276))
(stroke-role interior dark-hi 1.6 0.25 0.35 0.244 (curve 8 450 298 470 288 490 286))

(def tailf (ribbon 10 10 530 294 15 562 280 16 598 284 14 630 304 11 650 336 8 658 372 5 646 400 1.8))
(fill tailf dark 2.0 0.210 505 248 700 440)
(contour-ink tailf 505 248 700 440 2.0 dark 2.8 contour 0.232)
(stroke-role interior dark-hi 2.0 0.25 0.35 0.246 (curve 8 552 282 588 282 620 296 644 326))
(stroke-role interior dark-hi 1.8 0.25 0.35 0.248 (curve 8 548 292 584 296 612 312 636 344))

; ponytail tie (red accent)
(fill-shape red 0.216 (ring 540 294 9 19 28 26))
(stroke-closed-role contour red-deep 2.2 0.218 (ring 540 294 9 19 28 26))

; red sash at the waist, tails swept right
(do
  (fill-shape red 0.250 (list (vec 410 730) (vec 446 740) (vec 478 744) (vec 512 739) (vec 532 730) (vec 536 748) (vec 512 757) (vec 478 762) (vec 444 758) (vec 408 750)))
  (stroke-role contour red-deep 2.2 0.20 0.2 0.252 (curve 8 410 730 446 740 478 744 512 739 532 730))
  (stroke-role contour red-deep 2.2 0.2 0.2 0.254 (curve 8 408 750 444 758 478 762 512 757 536 748)))
(fill-shape red-deep 0.256 (ring 540 748 13 16 12 24))
(fill-shape red 0.258 (ring 538 746 10 13 12 24))
(def tail1 (ribbon 10 10 538 746 7 566 758 10 600 780 11 636 790 8 668 782 5 692 760 2))
(fill tail1 red 2.0 0.262 560 720 720 820)
(contour-ink tail1 560 720 720 820 2.0 red-deep 2.4 contour 0.270)
(stroke-role interior red-hi 1.8 0.25 0.35 0.272 (curve 8 570 758 596 772 628 780 656 774))
(def tail2 (ribbon 10 10 536 750 6 558 772 9 588 804 9 616 834 7 640 852 4 654 864 1.5))
(fill tail2 red 2.0 0.264 560 760 690 890)
(contour-ink tail2 560 760 690 890 2.0 red-deep 2.4 contour 0.274)
(stroke-role interior red-hi 1.8 0.25 0.35 0.276 (curve 8 564 776 586 800 612 830 636 852))
