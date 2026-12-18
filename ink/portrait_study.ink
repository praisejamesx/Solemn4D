; ============================================================================
;  SOLEMN 4D — PORTRAIT STUDY / THE SENTINEL
;  A head drawn the way a hand draws it: one pen, one trajectory per stroke,
;  one pressure curve per stroke.
;
;  Every mark is a (gesture nib role color tau pressure points...).
;  Nothing here is derived from a field and no form is assembled from
;  primitives. The drawing IS the performance: where the hand went, how hard
;  it pressed, where it bit and where it flicked, where it left paper alone.
;
;  Construction (measured, then trusted):
;    head: crown 236, chin 694, half-width 166  -> eye line 455,
;    brow 408, nose base 548, mouth 598, jaw corner 620, ear 418..552.
;  Light: upper left. The far (viewer right) side carries the shadow.
;
;  Reading order below = drawing order:
;    1. silhouette (two long pulls)
;    2. brows, eyes, nose, mouth + the small shadow shapes that sit on them
;    3. ears, far-side shadow crescent
;    4. neck + wedge cast shadow, shirt mass, collar + paper folds
;    5. hair mass (spotted black), strands, paper sheen
;    6. scar accent in crimson
; ============================================================================

(vgrad 0.00 #f8f4ec  0.55 #f4efe5  1.00 #eee8dc)

; ---- palette ---------------------------------------------------------------
(def ink        #15151a)
(def ink-mid    (alpha #15151a 0.86))
(def ink-soft   (alpha #15151a 0.62))
(def ink-faint  (alpha #15151a 0.40))
(def ink-sh     (alpha #15151a 0.88))
(def paper-hi   (alpha #f7f1e4 0.72))
(def paper-mid  (alpha #f7f1e4 0.42))
(def hair       #16161c)
(def cloth      #181920)
(def scar       (alpha #a8392a 0.92))
(def scar-soft  (alpha #a8392a 0.55))

; ---- nibs: (pen width min-ratio aspect angle drift flow soft wobble dry) ----
(def mount   (pen 9.0 0.05 0.60 38 12 0.97 0.90 0.10 0.03))  ; silhouette pull
(def form    (pen 5.0 0.04 0.46 38 10 0.95 0.78 0.08 0.02))  ; interior form
(def fine    (pen 2.8 0.04 0.50 40  8 0.90 0.72 0.06 0.00))  ; detail
(def lash    (pen 4.2 0.02 0.42 36  6 0.98 0.72 0.05 0.00))  ; lids, brows, flicks
(def dotpen  (pen 20.0 0.30 0.80 0 0 0.99 0.70 0.04 0.00))   ; pupils
(def gleam   (pen 6.0 0.30 0.85  0 0 1.00 0.60 0.02 0.00))   ; eye light
(def sheen   (pen 6.5 0.03 0.48 18 16 0.62 0.85 0.12 0.30))  ; broad paper highlight
(def sheen-f (pen 3.4 0.03 0.50 18 14 0.54 0.80 0.10 0.25))  ; thin paper highlight
(def strand  (pen 3.4 0.02 0.44 20 16 0.96 0.72 0.10 0.12))  ; escaping hair

; ---- pressure envelopes: (q t0 q0 t1 q1 ...) --------------------------------
(def pull    (quote (q 0 0.16  0.12 0.88  0.40 1.0  0.76 0.84  1.0 0.05)))
(def flick   (quote (q 0 0.50  0.26 1.0   1.0 0.03)))
(def even    (quote (q 0 0.55  0.10 0.94  0.88 0.94  1.0 0.50)))
(def whisper (quote (q 0 0.02  0.20 0.62  0.70 0.50  1.0 0.02)))
(def swell   (quote (q 0 0.10  0.18 0.90  0.55 1.0   0.82 0.85  1.0 0.04)))
(def brow    (quote (q 0 0.25  0.30 0.80  0.62 1.0   0.90 0.80  1.0 0.22)))
(def jawline (quote (q 0 0.10  0.12 0.80  0.42 1.0   0.72 0.92  1.0 0.28)))
(def lidheavy (quote (q 0 0.15  0.12 0.70  0.35 1.0  0.70 0.90  0.90 0.80  1.0 0.25)))
(def lip     (quote (q 0 0.20  0.18 0.80  0.50 0.95  0.86 0.75  1.0 0.20)))
(def accentl (quote (q 0 0.28  0.25 0.90  0.62 1.0   0.86 0.50  1.0 0.16)))
(def sheenp  (quote (q 0 0.05  0.25 0.85  0.60 0.70  0.85 0.55  1.0 0.04)))

(defn g (p r c t q pts) (gesture p r c t q pts))

; ============================================================================
;  1. SILHOUETTE — two long pulls. The hand does not lift between landmarks.
; ============================================================================
; jaw corner -> cheekbone -> temple -> skull -> crown -> far temple -> far cheek
(g mount contour ink 0.10 swell
   (list 444 622  431 560  428 500  435 448  449 390  472 328  516 272  578 236
         640 239  700 274  735 336  751 400  757 462  752 530))
; far jaw corner -> chin -> near jaw corner. Heavy through the chin.
(g mount contour ink 0.14 jawline
   (list 742 600  720 648  678 682  622 694  566 692  512 674  472 646  444 622))

; ============================================================================
;  2. FEATURES
; ============================================================================
; ---- brows: outer tail -> inner head, pressure blooms at the belly ----------
(g lash interior ink 0.20 brow (list 438 412  458 402  488 396  520 398  550 410))
(g lash interior ink 0.21 brow (list 734 410  712 400  684 394  652 396  624 408))

; ---- near eye ---------------------------------------------------------------
(g lash interior ink 0.25 lidheavy (list 436 436  448 446  472 431  498 431  522 441  542 460))
(g fine interior ink-soft 0.26 whisper (list 452 456  478 468  508 470  532 464  542 460))
(g fine interior ink-soft 0.26 whisper (list 444 440  478 420  516 420  546 442))
(g fine interior ink 0.27 even   (list 473 452  476 434  486 427  498 427  508 436  511 452))
(g dotpen accent ink 0.28 even   (list 491 437  492 452))
(g gleam accent paper-hi 0.29 even (list 486 440  487 446))
(g lash accent ink 0.29 flick    (list 438 434  430 424  424 416))

; ---- far eye ----------------------------------------------------------------
(g lash interior ink 0.31 lidheavy (list 738 436  726 446  706 432  680 430  654 440  634 458))
(g fine interior ink-soft 0.32 whisper (list 640 464  666 470  696 468  720 460  728 450))
(g fine interior ink-soft 0.32 whisper (list 636 438  664 416  700 418  730 436))
(g fine interior ink 0.33 even   (list 665 452  668 434  678 427  690 427  700 436  703 452))
(g dotpen accent ink 0.34 even   (list 683 437  684 452))
(g gleam accent paper-hi 0.35 even (list 678 440  679 446))
(g lash accent ink 0.35 flick    (list 742 436  750 426  756 418))

; ---- nose: short bridge shadow, tip hook, under-plane, wings, nostrils ------
(g fine interior ink-soft 0.39 whisper (list 602 418  600 448  593 478  586 506))
(g fine interior ink-soft 0.40 even    (list 616 520  614 538  604 548))
(g form interior ink 0.41 accentl (list 550 540  566 550  588 554  608 548  630 538))
(g fine interior ink-soft 0.42 even    (list 548 524  540 538  548 550  562 554))
(g fine interior ink-soft 0.42 even    (list 636 522  644 534  636 546))
(g lash accent ink 0.43 even   (list 556 540  560 545  568 546))
(g lash accent ink 0.43 even   (list 632 536  626 541  618 543))
; ---- mouth: upper lip one stroke with a dip at the philtrum -----------------
(g form interior ink 0.46 lip    (list 518 602  538 593  558 589  576 592  588 595  600 589  620 584  640 587  658 596))
(g fine interior ink-soft 0.47 whisper (list 552 606  574 612  596 612  618 606))
(g fine interior ink-soft 0.47 whisper (list 544 620  566 629  590 631  614 625  634 615))
(g lash accent ink 0.48 flick    (list 518 602  510 597))
(g lash accent ink 0.48 flick    (list 658 596  666 591))
(g fine interior ink-faint 0.48 whisper (list 588 564  588 578))
; shadow under the lower lip
(fill-shape ink-soft 0.49
  (list 566 622  584 628  602 626  614 620  598 632  580 632  568 627))

; ---- chin planes -------------------------------------------------------------
(g fine interior ink-soft 0.51 whisper (list 566 650  586 656  606 650))
(g fine interior ink-soft 0.51 whisper (list 546 676  578 686  610 682  632 670))

; ============================================================================
;  3. EARS AND THE FAR-SIDE SHADOW
; ============================================================================
(g form interior ink 0.53 even    (list 436 420  416 430  406 468  408 510  422 542  442 554))
(g fine interior ink-soft 0.53 whisper (list 428 444  418 476  424 508  438 528))
(g form interior ink 0.54 even    (list 752 418  772 430  782 466  780 508  766 540  748 552))
(g fine interior ink-soft 0.54 whisper (list 756 444  768 474  760 506  748 524))

; ============================================================================
;  4. NECK, CAST SHADOW, SHIRT
; ============================================================================
(g form interior ink 0.60 pull (list 498 656  490 700  484 750  486 800))
(g fine interior ink-soft 0.60 even (list 696 644  702 700  708 750  712 800))
(g fine interior ink-soft 0.61 whisper (list 648 690  656 730  664 764  672 796))
(g fine interior ink-faint 0.61 whisper (list 592 692  600 712  594 728))
; cast shadow: a wedge, widest at the shadow side, gone by the lit side
(fill-shape ink-sh 0.62
  (list 566 691  622 689  674 669  706 641  709 700  712 762  714 814
        690 800  670 758  648 730  616 712  588 702))

; shirt: one spotted mass, cut by the frame, neckline scooped for the neck
(fill-shape cloth 0.66
  (list 486 800  440 826  360 856  286 878  228 918  198 986  186 1076  178 1200
        172 1310  300 1310  595 1310  900 1310  1046 1310  1040 1200  1030 1076
        1012 986  980 918  920 876  852 848  770 822  712 800  682 838  644 864
        598 876  554 860  516 826))
; paper draws form back into the black
(g sheen interior paper-mid 0.68 sheenp (list 300 886  250 928  222 990  208 1060))
(g sheen-f interior paper-mid 0.68 sheenp (list 420 852  370 880  320 898))
(g sheen interior paper-mid 0.69 sheenp (list 900 880  952 918  980 984  994 1056))
(g sheen-f interior paper-mid 0.69 sheenp (list 800 834  852 856  900 870))
(g sheen-f interior paper-hi 0.70 sheenp (list 506 830  540 858  580 874))
(g sheen-f interior paper-mid 0.70 sheenp (list 700 830  664 858  622 872))
(g sheen-f interior paper-mid 0.71 sheenp (list 300 1040  318 1120  320 1210))
(g sheen-f interior paper-mid 0.71 sheenp (list 892 1030  874 1110  868 1200))
(g sheen-f interior paper-mid 0.71 sheenp (list 576 950  604 1040  612 1140))

; ============================================================================
;  5. HAIR — spotted black, then the pen goes back in with paper and strand
; ============================================================================
; mass, part on the left, sweep crossing the forehead to the right temple
(fill-shape hair 0.74
  (list 446 396  416 384  392 342  388 292  406 244  444 208  486 186  540 158
        600 136  664 132  728 156  780 198  808 254  814 322  802 380  770 408  752 398
        740 356  718 340  692 344  662 362  630 374  600 368  568 346  536 326
        506 322  478 332  458 350))
; one short lock at the lit temple, one long lock on the shadow side
(fill-shape hair 0.76
  (list 446 350  418 396  398 456  394 520  410 566  420 516  424 460  436 400  452 356))
(fill-shape hair 0.77
  (list 776 356  802 416  810 484  794 548  764 606  770 544  762 482  746 420  734 372))

; escaping strands — the pen flicks past the mass
(g strand contour ink 0.79 flick (list 424 176  396 142  376 114))
(g strand contour ink 0.79 flick (list 704 152  746 122  772 98))
(g strand contour ink 0.80 flick (list 792 202  832 188  862 176))
(g strand contour ink 0.80 flick (list 386 290  356 312  338 352))
(g strand contour ink 0.80 flick (list 404 540  398 580  408 614))
(g strand contour ink 0.81 flick (list 768 596  758 634  742 660))
(g strand contour ink 0.81 flick (list 544 144  548 116  542 92))
(g strand contour ink 0.81 flick (list 612 140  622 110  640 90))

; sheen: dry paper dragged along the skull and the locks
(g sheen interior paper-hi 0.83 sheenp (list 466 204  536 170  614 162  690 186))
(g sheen interior paper-mid 0.83 sheenp (list 416 250  476 206  556 184  634 186))
(g sheen-f interior paper-mid 0.84 sheenp (list 388 300  438 246  508 214))
(g sheen interior paper-hi 0.84 sheenp (list 708 202  764 242  796 298  804 350))
(g sheen-f interior paper-hi 0.85 sheenp (list 648 198  718 218  772 266  796 328))
(g sheen-f interior paper-hi 0.85 sheenp (list 414 400  406 460  410 516  420 552))
(g sheen-f interior paper-hi 0.86 sheenp (list 800 404  804 462  792 516  776 552))
(g sheen-f interior paper-mid 0.86 sheenp (list 518 330  552 338  584 358))
(g sheen-f interior paper-mid 0.87 sheenp (list 646 336  678 340  706 354))

; ============================================================================
;  6. SCAR — one crimson accent, two broken passes
; ============================================================================
(g fine interior scar 0.92 whisper (list 452 500  462 524  474 548  490 566))
(g fine interior scar-soft 0.93 whisper (list 458 502  468 524  480 548))
