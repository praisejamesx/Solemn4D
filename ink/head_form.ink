; ============================================================================
;  SOLEMN 4D — PLATE 09: "SUBJECT 09"  (authored in Ink, derived by engine)
;
;  Form -> Project -> Select -> Hand, plus authored graphic layers.
;
;  There is no head in Rust. This file IS the form (a posed volumetric model
;  written as a signed-distance expression) and the graphic design (disc,
;  HUD gauge, paper silhouette, cel shading clipped to the projected form,
;  hair, techwear coat, typography).
;
;  F(x y) samples the front surface of the form at model (x,y) and projects
;  it, so lids, brows, lips and shadows hug the real relief and turn with it.
;  P(x y z) projects a raw model point (hair, ear, jacket).
;  K(x y) is a garment point on a panel anchored to the neck/collar.
; ============================================================================

; @param yaw     0.30  -1.20  1.20
; @param pitch  -0.04  -0.55  0.55
; @param light  -0.75  -1.60  1.60
; @param size   560.0  460.0  660.0
; @param jaw     1.00   0.70  1.30
; @param nose    1.00   0.70  1.40
; @param mouth   1.00   0.70  1.40
; @param brow    1.00   0.60  1.40
; @param eye     1.00   0.70  1.30
; @param socket  0.055  0.02  0.10
; @param widen   0.00  -0.08  0.08
; @param lengthen 0.00  -0.08  0.08

(vgrad 0.00 #f8f4ec  0.55 #f4efe5  1.00 #ece5d8)

; ---- tagged-list constructors for the form algebra --------------------------
(defn sph (x y z r) (list (quote sphere) x y z r))
(defn ell (x y z rx ry rz) (list (quote ellipsoid) x y z rx ry rz))
(defn cap (ax ay az bx by bz r) (list (quote capsule) ax ay az bx by bz r))
(defn box (x y z hx hy hz) (list (quote box) x y z hx hy hz))
(defn half (nx ny nz d) (list (quote half) nx ny nz d))
(defn su (k a b) (list (quote smooth) k a b))
(defn cu (a b) (list (quote sub) a b))
(defn scu (k a b) (list (quote smooth-sub) a b k))
(defn intr (a b) (list (quote inter) a b))
(defn mx (a) (list (quote mirror-x) a))
(defn rot (rx ry rz a) (list (quote rot) rx ry rz a))
(defn at (x y z a) (list (quote at) x y z a))

; ---- FORM: model space, +y up, +z toward camera, head ≈ 1.0 unit tall ------
(def cranium (ell 0 0.130 -0.030 0.345 0.350 0.355))
(def face    (ell 0 -0.100 0.075 0.295 0.300 0.290))
(def jawmass (ell 0 -0.240 0.090 (* 0.235 jaw) 0.175 0.220))
(def chin    (ell 0 -0.400 0.195 (* 0.085 jaw) 0.065 0.078))
(def cheeks  (mx (ell 0.205 -0.075 0.170 0.075 0.085 0.100)))
(def browridge (cap -0.150 0.082 0.295 0.150 0.082 0.295 (* 0.026 brow)))

; eye sockets carved as shallow depressions; eyeballs seated inside
(def sockets  (mx (ell 0.130 0.010 0.300 0.075 0.040 0.058)))
(def eyeballs (mx (sph 0.130 0.005 0.268 0.058)))

; nose
(def bridge (cap 0 0.070 0.300 0 (* -0.100 nose) 0.365 0.031))
(def tip    (sph 0 (* -0.135 nose) 0.398 0.035))
(def wings  (mx (sph 0.036 (* -0.146 nose) 0.355 0.022)))

; lips: small soft volumes (the mouth line itself is authored line-art)
(def upperlip (ell 0 -0.225 0.352 (* 0.090 mouth) 0.020 0.024))
(def lowerlip (ell 0 -0.258 0.347 (* 0.080 mouth) 0.026 0.026))

; neck
(def neck (cap 0 -0.340 -0.055 0 -0.710 -0.085 0.142))
(def ears (mx (ell 0.322 0.020 0.026 0.034 0.078 0.046)))

; ---- assembly ----------------------------------------------------------------
(def h (su 0.080 cranium face))
(def h (su 0.050 h jawmass))
(def h (su 0.038 h (su 0.038 chin cheeks)))
(def h (su 0.030 h browridge))
(def h (scu (* socket 0.45) h sockets))
(def h (su 0.006 h eyeballs))
(def h (su 0.026 h bridge))
(def h (su 0.022 h (su 0.018 tip wings)))
(def h (su 0.020 h (su 0.014 upperlip lowerlip)))
(def h (su 0.022 h ears))
(def h (su 0.065 h neck))
(def head h)

; ---- palette -----------------------------------------------------------------
(def ink      #14141a)
(def ink2     #1e1f28)
(def ink3     #2c2e3a)
(def ink4     #3b3d4c)
(def paper    #f8f2e6)
(def crimson  #b23a2e)
(def redhot   #cf4531)
(def reddeep  #8c2c24)
(def redink   #6b211c)
(def skin     #f7eddc)
(def skin-sh  #d7b3a3)
(def skin-dp  #b88675)
(def lipcol   #c27a6c)
(def lipsh    #9e594e)

; ---- pens (scaled with the form) -----------------------------------------------
(def linepen  (pen (* size 0.0092) 0.20 0.72 22 8 0.97 0.72 0.05 0.015))
(def lippen   (pen (* size 0.0094) 0.22 0.70 22 6 0.97 0.70 0.04 0.012))
(def lashpen  (pen (* size 0.0120) 0.24 0.78 18 5 0.97 0.70 0.035 0.008))
(def browpen  (pen (* size 0.0142) 0.24 0.74 20 6 0.97 0.72 0.045 0.012))
(def finepen  (pen (* size 0.0048) 0.18 0.60 24 6 0.95 0.66 0.045 0.015))
(def wingpen  (pen (* size 0.0088) 0.16 0.66 24 5 0.96 0.68 0.04 0.012))
(def foldpen  (pen (* size 0.0210) 0.14 0.80 0 0 0.90 0.90 0.07 0.06))
(def seamfine (pen (* size 0.0036) 0.20 0.75 0 0 0.92 0.80 0.04 0.02))
(def gleampen (pen (* size 0.0088) 0.30 0.86 0 0 1.00 0.60 0.02 0.00))
(def scarpen  (pen (* size 0.0108) 0.08 0.50 34 9 0.92 0.75 0.05 0.03))
(def sheenpen (pen (* size 0.0080) 0.10 0.52 28 6 0.96 0.62 0.04 0.02))
(def sheenB   (pen (* size 0.0180) 0.10 0.55 26 5 0.97 0.62 0.035 0.015))
(def redpen   (pen (* size 0.0062) 0.16 0.72 0 0 0.97 0.66 0.03 0.01))
(def zipfine  (pen (* size 0.0052) 0.30 0.90 0 0 0.97 0.70 0.02 0.01))

(def cxp (/ W 2))
(def cyp (* H 0.44))

; raw model point -> page
(defn P (x y z) (project head x y z yaw pitch size cxp cyp))
; front surface of the form at model (x y) -> page
(defn F (x y) (on head x y yaw pitch size cxp cyp))
; garment point anchored to the neck column (center x = 612)
(defn Kc (x y) (P x y -0.09))

; ---- page-space fields from the model ------------------------------------------
(def cyw (cos yaw)) (def syw (sin yaw)) (def cpt (cos pitch)) (def spt (sin pitch))
(def a11 cyw) (def a12 (* spt syw)) (def a13 (* (- 0 cpt) syw))
(def a22 cpt) (def a23 spt)

; projected ellipse field of a model-space axis-aligned ellipsoid + pad px
(defn ef (cx cy cz rx ry rz pad)
  (let ((qa (+ (* a11 a11 rx rx) (* a12 a12 ry ry) (* a13 a13 rz rz)))
        (qb (+ (* a12 a22 ry ry) (* a13 a23 rz rz)))
        (qc (+ (* a22 a22 ry ry) (* a23 a23 rz rz)))
        (tr (+ qa qc)) (det (- (* qa qc) (* qb qb)))
        (disc (sqrt (max 0.0 (- (* tr tr) (* 4 det)))))
        (l1 (* 0.5 (+ tr disc))) (l2 (* 0.5 (- tr disc)))
        (r1 (+ (* size (sqrt (max 0.0 l1))) pad))
        (r2 (+ (* size (sqrt (max 0.0 l2))) pad))
        (th (* -28.64789 (atan2 (* 2 qb) (- qa qc))))
        (c (P cx cy cz)))
    (ellipse (vx c) (vy c) r1 r2 th)))

; variable-radius ribbon field through page points `pts` with radii `rs`
(defn ribv (pts rs)
  (let ((n (- (len pts) 1)))
    (union (map (fn (i)
      (let ((p (nth i pts)) (q (nth (+ i 1) pts)) (ra (nth i rs)) (rb (nth (+ i 1) rs)))
        (taper (vx p) (vy p) (vx q) (vy q) ra rb)))
      (range 0 n 1)))))
(defn catmull (p0 p1 p2 p3 t)
  (let ((t2 (* t t)) (t3 (* t2 t)))
    (vmul (vadd (vadd (vmul p1 2.0) (vmul (vsub p2 p0) t))
                (vadd (vmul (vsub (vadd (vmul p0 2.0) (vmul p2 4.0)) (vadd (vmul p1 5.0) p3)) t2)
                      (vmul (vadd (vsub p3 p0) (vmul (vsub p1 p2) 3.0)) t3)))
          0.5)))
(defn ribc (pts rs)
  (let ((n (len pts)) (m 6) (tot (* (- (len pts) 1) 6)))
    (let ((pts2 (map (fn (j)
        (let ((i (floor (/ j m))) (k (- j (* i m))))
          (let ((p0 (nth (max 0 (- i 1)) pts)) (p1 (nth i pts))
                (p2 (nth (min (- n 1) (+ i 1)) pts)) (p3 (nth (min (- n 1) (+ i 2)) pts)))
            (catmull p0 p1 p2 p3 (/ k m)))))
      (range 0 tot 1)))
      (rs2 (map (fn (j)
        (let ((i (floor (/ j m))) (k (- j (* i m))))
          (let ((r1 (nth i rs)) (r2 (nth (+ i 1) rs)))
            (+ r1 (* (- r2 r1) (/ k m))))))
      (range 0 tot 1))))
      (ribv (concat pts2 (list (nth (- n 1) pts)))
            (concat rs2 (list (nth (- n 1) rs)))))))
(defn mirx (pts) (map (fn (p) (vec (- 1224 (vx p)) (vy p))) pts))
(defn rev (pts) (map (fn (i) (nth (- (- (len pts) 1) i) pts)) (range 0 (len pts) 1)))
(defn lerpl (pts t)
  (let ((n (- (len pts) 1)) (f (* t n)) (i (min (- n 1) (max 0 (floor f)))) (u (- f i)))
    (vlerp (nth i pts) (nth (+ i 1) pts) u)))
(defn arcp (cx cy r a0 a1 n)
  (map (fn (i) (let ((a (* 0.0174533 (+ a0 (* (- a1 a0) (/ i n))))))
    (vec (+ cx (* r (cos a))) (+ cy (* r (sin a)))))) (range 0 (+ n 1) 1)))
(defn arcfield (cx cy r) (circle cx cy r))

; ============================================================================
;  BACKGROUND (Flat): disc, print texture, rings, gauge
; ============================================================================
(def dcx 595) (def dcy 555) (def dr 335)
(def disc (circle dcx dcy dr))

(patch flat crimson 0.100 (loop dcx dcy dr 128))

; Ben-Day shadow crescent inside the disc (risograph print texture)
(def cres (inter disc (sub disc (circle 558 508 316))))
(halftone-ink cres 248 206 942 912 11.5 32 3.5 16 (alpha redink 0.78) flat 0.102)

; radial guilloche lines on the lit upper-left of the disc, barely there
(def glit (inter disc (sub (circle 632 592 335) (circle 632 592 292))))
(hatch-ink glit 248 206 942 912 64 13 1.0 (alpha paper 0.22) flat 0.103)

; rings around the disc
(stroke-role flat ink 2.0 0 0 0.104 (loop dcx dcy 356 128))
(stroke-role flat paper 4.6 0 0 0.105 (loop dcx dcy 302 128))
(stroke-role flat (alpha paper 0.9) 1.5 0 0 0.106 (loop dcx dcy 286 128))

; HUD gauge: ticks on the upper arc (160 deg .. 380 deg), every 5 deg
(map (fn (i)
  (let ((a (* (+ 160 (* i 5)) 0.0174533))
        (maj (= (frac (/ i 6)) 0.0))
        (r0 362) (r1 (if maj 382 372)))
    (stroke-role flat ink (if maj 2.4 1.5) 0 0 (+ 0.107 (* i 0.0004))
      (vec (+ dcx (* r0 (cos a))) (+ dcy (* r0 (sin a))))
      (vec (+ dcx (* r1 (cos a))) (+ dcy (* r1 (sin a)))))))
  (range 0 45 1))

; gauge arcs (crimson accent + ink secondary)
(stroke-role flat redhot 5.0 0 0 0.125 (arcp dcx dcy 392 183 207 14))
(stroke-role flat ink 2.6 0 0 0.126 (arcp dcx dcy 392 -170 -150 10))
(stroke-role flat (alpha ink 0.55) 1.4 0 0 0.127 (arcp dcx dcy 376 213 242 12))
(stroke-role flat (alpha ink 0.55) 1.4 0 0 0.128 (arcp dcx dcy 376 -140 -110 12))

; ============================================================================
;  FIGURE (Flat): derived silhouette, shaped cel shadow, coat, hair
; ============================================================================
; Derive the form: res 400 | no derived creases/hatch | base fill = lit skin.
; Shadow is authored as page-space fields clipped to the projected form, so it
; can never leak past the silhouette stroke.
(derive head yaw pitch light size (/ W 2) (* H 0.44) 400 0 0 skin)

; projected skin field = smooth union of the model's volumes, in page space
(def facefield
  (smooth (* size 0.050)
    (list
      (ef 0 0.130 -0.030 0.345 0.350 0.355 3.2)
      (ef 0 -0.100 0.075 0.295 0.300 0.290 3.2)
      (ef 0 -0.240 0.090 (* 0.235 jaw) 0.175 0.220 3.0)
      (ef 0 -0.400 0.195 (* 0.085 jaw) 0.065 0.078 2.4)
      (ef 0.205 -0.075 0.170 0.075 0.085 0.100 2.4)
      (ef -0.205 -0.075 0.170 0.075 0.085 0.100 2.4)
      (ef 0 0.082 0.295 (* 0.17 brow) (* 0.034 brow) (* 0.040 brow) 2.0)
      (ef 0.130 0.005 0.268 0.058 0.058 0.058 1.6)
      (ef -0.130 0.005 0.268 0.058 0.058 0.058 1.6)
      (ef 0 -0.525 -0.070 0.142 0.327 0.142 1.6)
      (ef 0.322 0.020 0.026 0.034 0.078 0.046 2.0)
      (ef -0.322 0.020 0.026 0.034 0.078 0.046 2.0)
      (ef 0.036 (* -0.146 nose) 0.355 0.022 0.022 0.022 1.6)
      (ef -0.036 (* -0.146 nose) 0.355 0.022 0.022 0.022 1.6)
      (ef 0 (* -0.135 nose) 0.398 0.035 0.035 0.035 1.6)
      (ef 0 (* -0.020 nose) 0.340 0.031 0.085 0.040 1.4))))

; ---- shaped cel shadow on the camera-right side ------------------------------
(def shadowR
  (ribc (list (F 0.160 0.175) (F 0.232 0.100) (F 0.268 0.010) (F 0.280 -0.095)
              (F 0.262 -0.200) (F 0.224 -0.300) (F 0.160 -0.392) (F 0.066 -0.450)
              (F -0.030 -0.482))
        (list (* size 0.003) (* size 0.050) (* size 0.064) (* size 0.068)
              (* size 0.064) (* size 0.056) (* size 0.042) (* size 0.020)
              (* size 0.002))))
(fill (inter facefield shadowR) skin-sh 1.4 0.112 300 120 910 990)

; nose plane: the right side of the bridge and tip sit in shadow
(def shadowNose
  (ribc (list (F 0.028 0.050) (F 0.030 0.015) (F 0.036 -0.030) (F 0.044 -0.075)
              (F 0.055 -0.112) (F 0.066 -0.140))
        (list (* size 0.002) (* size 0.007) (* size 0.010) (* size 0.011)
              (* size 0.009) (* size 0.002))))
(fill (inter facefield shadowNose) (alpha skin-sh 0.80) 1.4 0.113 500 420 730 650)

; socket shade over the lit eye
(def socketL
  (ribc (list (F -0.066 0.090) (F -0.128 0.092) (F -0.188 0.080))
        (list (* size 0.002) (* size 0.014) (* size 0.002))))
(fill (inter facefield socketL) (alpha skin-sh 0.34) 1.4 0.1135 390 420 570 530)

; cheekbone hollow on the lit side (very soft)
(def cheek-sh
  (ribc (list (F -0.250 -0.075) (F -0.232 -0.135) (F -0.198 -0.195) (F -0.155 -0.245))
        (list (* size 0.002) (* size 0.009) (* size 0.013) (* size 0.002))))
; (cheek hollow removed: the lit plane reads cleaner flat)

; ---- hair silhouette (defined before the fringe shadow it casts) -------------
(def hair-outer (list
  (P -0.320 0.025 0.062) (P -0.352 0.100 0.046) (P -0.380 0.180 0.030)
  (P -0.388 0.262 0.016) (P -0.356 0.352 0.000) (P -0.292 0.430 -0.018)
  (P -0.205 0.482 -0.032) (P -0.105 0.512 -0.042) (P 0.010 0.520 -0.046)
  (P 0.130 0.505 -0.042) (P 0.245 0.468 -0.030) (P 0.340 0.405 -0.014)
  (P 0.400 0.325 0.000) (P 0.425 0.250 0.014) (P 0.416 0.182 0.028)
  (P 0.388 0.143 0.037) (P 0.360 0.112 0.046)))
(def hairline (list
  (F 0.332 0.112) (F 0.302 0.082) (F 0.262 0.128) (F 0.212 0.160)
  (F 0.172 0.196) (F 0.148 0.226) (F 0.108 0.160) (F 0.074 0.098)
  (F 0.034 0.140) (F -0.016 0.174) (F -0.070 0.200) (F -0.124 0.222)
  (F -0.178 0.208) (F -0.232 0.172) (F -0.276 0.120) (F -0.304 0.064)
  (F -0.294 0.032)))
(def fringes
  (ribv hairline (list (* size 0.002) (* size 0.008) (* size 0.014) (* size 0.013)
    (* size 0.014) (* size 0.011) (* size 0.017) (* size 0.017) (* size 0.014)
    (* size 0.013) (* size 0.011) (* size 0.010) (* size 0.009) (* size 0.007)
    (* size 0.006) (* size 0.004) (* size 0.002))))
(fill (inter facefield fringes) (alpha skin-sh 0.62) 1.4 0.116 360 330 820 570)

; ============================================================================
;  GARMENT (Flat): crimson roll-neck, techwear coat, collar, zip, panels
; ============================================================================
; crimson roll-neck hugging the neck (visible above the coat collar)
(def knit (union (list (rect 516 808 708 945) (ellipse 612 810 (* size 0.171) (* size 0.030) 0))))
(fill knit crimson 1.6 0.130 490 760 740 960)
(fill (inter knit (rect 664 780 740 960)) (alpha reddeep 0.55) 1.6 0.1305 640 770 720 960)
(stroke-role flat ink 4.6 0 0 0.129 (concat (list (vec 516 930))
  (map (fn (k) (let ((a (* 3.14159 (- 1.0 (/ k 14)))))
    (vec (+ 612 (* 96 (cos a))) (- 810 (* 17 (sin a)))))) (range 0 15 1))
  (list (vec 708 930))))
(stroke-role flat reddeep 3.0 0.1 0.6 0.131 (vec 528 824) (vec 612 819) (vec 696 824))
(stroke-role flat reddeep 3.0 0.1 0.6 0.132 (vec 522 846) (vec 612 841) (vec 702 846))
(stroke-role flat (alpha paper 0.30) 2.2 0.2 0.7 0.133 (vec 532 800) (vec 524 870))

; coat silhouette (structured shoulders, A-line body, bleeds off the frame)
(def coatL (list (Kc -0.20 -0.660) (Kc -0.36 -0.664) (Kc -0.50 -0.684)
  (Kc -0.60 -0.716) (Kc -0.70 -0.770) (Kc -0.79 -0.840) (Kc -0.87 -0.925)
  (Kc -0.94 -1.020) (Kc -1.00 -1.120) (Kc -1.06 -1.235) (Kc -1.11 -1.350)
  (Kc -1.15 -1.470) (Kc -1.18 -1.590) (Kc -1.19 -1.680) (Kc -1.20 -1.950)
  (Kc -1.20 -2.400)))
(def coat (concat coatL (rev (mirx coatL))))
(patch flat ink 0.140 coat)

; collar: black stand collar over the roll-neck
(def collarpts (list
  (vec 470 900) (vec 486 872) (vec 508 854) (vec 536 845) (vec 576 842)
  (vec 612 846) (vec 648 842) (vec 688 845) (vec 716 854) (vec 738 872)
  (vec 754 900) (vec 736 940) (vec 612 958) (vec 488 940)))
(patch flat ink 0.150 collarpts)
(stroke-role flat (alpha paper 0.34) 2.2 0.1 0.4 0.151
  (vec 486 876) (vec 518 852) (vec 560 843) (vec 612 847) (vec 664 843)
  (vec 706 852) (vec 738 876))
(stroke-role flat reddeep 2.4 0.1 0.5 0.152
  (vec 500 864) (vec 532 846) (vec 572 838) (vec 612 842) (vec 652 838)
  (vec 692 846) (vec 724 864))

; diagonal chest panel (ink2) with crimson piping and topstitch
(def panelpts (concat
  (list (Kc -0.56 -0.740) (Kc -0.34 -0.800) (Kc -0.05 -0.890) (Kc 0.24 -0.985)
        (Kc 0.52 -1.060) (Kc 0.66 -1.085))
  (list (Kc 0.70 -1.115) (Kc 0.56 -1.190) (Kc 0.26 -1.100) (Kc -0.04 -1.005)
        (Kc -0.36 -0.915) (Kc -0.58 -0.852))))
(patch flat ink2 0.142 panelpts)
(stroke-role flat redhot 4.6 0 0 0.144 (Kc -0.56 -0.740) (Kc -0.34 -0.800)
  (Kc -0.05 -0.890) (Kc 0.24 -0.985) (Kc 0.52 -1.060) (Kc 0.67 -1.088))
(stroke-role flat (alpha paper 0.36) 1.5 0 0 0.145 (Kc -0.58 -0.850)
  (Kc -0.36 -0.913) (Kc -0.04 -1.003) (Kc 0.26 -1.098) (Kc 0.56 -1.188)
  (Kc 0.70 -1.113))

; sleeve seams
(stroke-role flat (alpha ink 0.9) 5.0 0 0 0.146 (Kc -0.645 -0.756) (Kc -0.622 -0.900)
  (Kc -0.603 -1.060) (Kc -0.611 -1.240) (Kc -0.650 -1.420))
(stroke-role flat (alpha ink 0.9) 5.0 0 0 0.1465 (Kc 0.645 -0.756) (Kc 0.622 -0.900)
  (Kc 0.603 -1.060) (Kc 0.611 -1.240) (Kc 0.650 -1.420))
(stroke-role flat (alpha paper 0.28) 2.0 0 0 0.147 (Kc -0.635 -0.762)
  (Kc -0.612 -0.900) (Kc -0.593 -1.060) (Kc -0.601 -1.240) (Kc -0.640 -1.420))
(stroke-role flat (alpha paper 0.28) 2.0 0 0 0.148 (Kc 0.635 -0.762)
  (Kc 0.612 -0.900) (Kc 0.593 -1.060) (Kc 0.601 -1.240) (Kc 0.640 -1.420))

; soft fold swashes (lighter ink) across the coat
(defn fold (pts w tau) (gesture (pen (* size w) 0.12 0.80 0 0 0.88 0.92 0.07 0.06)
  interior ink3 tau (quote (q 0 0.05 0.25 0.85 0.75 0.70 1.0 0.02)) pts))
(fold (list (Kc -0.56 -0.765) (Kc -0.44 -0.825) (Kc -0.31 -0.865)) 0.018 0.50)
(fold (list (Kc -0.60 -0.905) (Kc -0.49 -0.985) (Kc -0.41 -1.055)) 0.022 0.505)
(fold (list (Kc -0.80 -0.880) (Kc -0.90 -1.000) (Kc -0.95 -1.150)) 0.018 0.51)
(fold (list (Kc 0.56 -0.780) (Kc 0.44 -0.840) (Kc 0.31 -0.878)) 0.018 0.515)
(fold (list (Kc 0.60 -0.925) (Kc 0.48 -1.010) (Kc 0.40 -1.085)) 0.022 0.52)
(fold (list (Kc 0.82 -0.900) (Kc 0.92 -1.030) (Kc 0.97 -1.190)) 0.018 0.525)
(fold (list (Kc -0.82 -1.10) (Kc -0.68 -1.18) (Kc -0.56 -1.24)) 0.014 0.53)
(fold (list (Kc 0.82 -1.12) (Kc 0.70 -1.21) (Kc 0.60 -1.27)) 0.014 0.535)

; zipper: groove, teeth, pull (ends above the title block)
(stroke-role flat (alpha paper 0.85) 2.2 0 0 0.155 (vec 612 848) (vec 612 1168))
(stroke-role flat redhot 9.0 0 0 0.154 (vec 612 848) (vec 612 882))
(map (fn (i) (let ((y (+ 890 (* i 9))))
  (stroke-role flat (alpha paper 0.62) 1.5 0  0 (+ 0.156 (* i 0.0002)) (vec 606 y) (vec 618 y))))
  (range 0 30 1))
(patch flat redhot 0.160 (vec 604 880) (vec 620 880) (vec 623 904) (vec 612 914) (vec 601 904))
(stroke-role flat (alpha paper 0.85) 2.0 0 0 0.161 (vec 608 888) (vec 608 902))

; hair mass over the cranium
(patch flat ink 0.165 (concat hair-outer hairline))

; ============================================================================
;  AUTHORED LINE-ART + ACCENTS (painted above the flats)
; ============================================================================
(def er 0.130) (def el (* -0.130))

; ---- hair sheen: bone ribbons + strand lines -----------------------------------
(def sheen1 (ribc (list (P -0.318 0.250 0.024) (P -0.268 0.326 0.008)
                        (P -0.190 0.394 -0.010) (P -0.092 0.446 -0.030)
                        (P -0.034 0.464 -0.038))
                  (list (* size 0.002) (* size 0.015) (* size 0.019) (* size 0.014) (* size 0.002))))
(def sheen2 (ribc (list (P 0.040 0.478 -0.042) (P 0.150 0.462 -0.036)
                        (P 0.258 0.418 -0.022) (P 0.340 0.360 -0.006)
                        (P 0.372 0.322 0.002))
                  (list (* size 0.002) (* size 0.016) (* size 0.019) (* size 0.014) (* size 0.002))))
(def sheen3 (ribc (list (P -0.330 0.190 0.032) (P -0.316 0.226 0.028)
                        (P -0.300 0.256 0.020))
                  (list (* size 0.002) (* size 0.005) (* size 0.002))))
(fill (union (list sheen1 sheen2 sheen3)) (alpha paper 0.86) 1.6 0.170 340 250 840 560)

(gesture sheenpen accent (alpha paper 0.62) 0.174 (quote (q 0 0.06 0.3 0.82 0.75 0.62 1.0 0.02))
  (P -0.310 0.262 0.022) (P -0.230 0.352 0.002) (P -0.130 0.418 -0.018) (P -0.020 0.458 -0.036))
(gesture sheenpen accent (alpha paper 0.50) 0.175 (quote (q 0 0.06 0.3 0.82 0.75 0.62 1.0 0.02))
  (P -0.230 0.318 0.018) (P -0.140 0.382 -0.002) (P -0.040 0.420 -0.020))
(gesture sheenpen accent (alpha paper 0.58) 0.176 (quote (q 0 0.06 0.3 0.82 0.75 0.62 1.0 0.02))
  (P 0.060 0.500 -0.044) (P 0.165 0.486 -0.038) (P 0.268 0.444 -0.026) (P 0.352 0.380 -0.010))
(gesture sheenpen accent (alpha paper 0.44) 0.177 (quote (q 0 0.06 0.3 0.82 0.75 0.62 1.0 0.02))
  (F 0.150 0.226) (P 0.160 0.170 0.318) (P 0.200 0.140 0.305) (F 0.246 0.128))
(gesture sheenpen accent (alpha paper 0.40) 0.178 (quote (q 0 0.06 0.3 0.82 0.75 0.62 1.0 0.02))
  (F -0.080 0.202) (P -0.060 0.160 0.330) (P -0.010 0.128 0.330) (F 0.030 0.140))
(gesture sheenpen accent (alpha paper 0.36) 0.179 (quote (q 0 0.06 0.3 0.82 0.75 0.62 1.0 0.02))
  (P -0.340 0.190 0.034) (P -0.320 0.262 0.022) (F -0.280 0.140))

; crimson rim light on the shadow-side edge of the hair
(stroke-role accent redhot 3.6 0.2 0.25 0.180 (P 0.426 0.250 0.014)
  (P 0.414 0.186 0.028) (P 0.386 0.145 0.037) (P 0.360 0.114 0.046))

; ---- eyes ----------------------------------------------------------------------
(def eye-y 0.008)
(def iris-r (* size 0.0315))
(defn iris-R () (F er eye-y))
(defn iris-L () (F el eye-y))
(def iR (iris-R)) (def iL (iris-L))
; limbal ring, iris, shaded top, pupil, glints
(patch interior reddeep 0.258 (loop (vx iR) (vy iR) iris-r iris-r))
(patch interior reddeep 0.2581 (loop (vx iL) (vy iL) iris-r iris-r))
(patch interior crimson 0.259 (loop (vx iR) (+ (vy iR) (* size 0.0035)) (* iris-r 0.86) (* iris-r 0.86)))
(patch interior crimson 0.2591 (loop (vx iL) (+ (vy iL) (* size 0.0035)) (* iris-r 0.86) (* iris-r 0.86)))
(patch interior ink 0.260 (loop (vx iR) (+ (vy iR) (* size 0.0010)) (* iris-r 0.36) (* iris-r 0.36)))
(patch interior ink 0.2601 (loop (vx iL) (+ (vy iL) (* size 0.0010)) (* iris-r 0.36) (* iris-r 0.36)))
(patch interior paper 0.262 (loop (- (vx iR) (* size 0.0090)) (- (vy iR) (* size 0.0095)) (* size 0.0042) (* size 0.0042)))
(patch interior paper 0.2621 (loop (- (vx iL) (* size 0.0090)) (- (vy iL) (* size 0.0095)) (* size 0.0042) (* size 0.0042)))
(patch interior paper 0.263 (loop (+ (vx iR) (* size 0.0065)) (+ (vy iR) (* size 0.0080)) (* size 0.0020) (* size 0.0020)))
(patch interior paper 0.2631 (loop (+ (vx iL) (* size 0.0065)) (+ (vy iL) (* size 0.0080)) (* size 0.0020) (* size 0.0020)))
(stroke-role interior ink 1.8 0.1 0.3 0.264 (loop (vx iR) (vy iR) iris-r iris-r))
(stroke-role interior ink 1.8 0.1 0.3 0.2641 (loop (vx iL) (vy iL) iris-r iris-r))

; lids: parametric arcs on the surface; s=+1 right eye, s=-1 left eye
(defn ulid (e s t)
  (F (+ e (* s (+ -0.090 (* 0.180 t))))
     (+ 0.002 (* 0.026 (pow (sin (* 3.14159 t)) 0.78)) (* 0.007 t))))
(defn llid (e s t)
  (F (+ e (* s (+ 0.070 (* -0.126 t))))
     (+ -0.024 (* -0.008 (sin (* 3.14159 t))) (* -0.004 t))))
(defn crease (e s t)
  (F (+ e (* s (+ -0.062 (* 0.128 t))))
     (+ 0.022 (* 0.022 (pow (sin (* 3.14159 t)) 0.85)) (* 0.008 t))))
(def esteps (range 0 1.001 0.06))
(def q-lash (quote (q 0 0.26 0.12 0.95 0.55 1.00 0.86 0.72 1.0 0.10)))
(def q-lid  (quote (q 0 0.04 0.30 0.72 0.80 0.62 1.0 0.04)))
(def q-lid2 (quote (q 0 0.10 0.22 0.50 0.70 0.56 1.0 0.16)))
(def q-brow (quote (q 0 0.30 0.16 0.96 0.50 1.00 0.84 0.62 1.0 0.06)))

(gesture lashpen interior ink 0.270 q-lash (map (fn (t) (ulid er 1 t)) esteps))
(gesture lashpen interior ink 0.271 q-lash (map (fn (t) (ulid el -1 t)) esteps))
(gesture finepen interior (alpha ink 0.70) 0.272 q-lid (map (fn (t) (llid er 1 t)) esteps))
(gesture finepen interior (alpha ink 0.70) 0.273 q-lid (map (fn (t) (llid el -1 t)) esteps))
(gesture finepen interior (alpha ink 0.50) 0.274 (quote (q 0 0.02 0.3 0.6 0.75 0.5 1.0 0.02)) (map (fn (t) (crease er 1 t)) esteps))
(gesture finepen interior (alpha ink 0.50) 0.275 (quote (q 0 0.02 0.3 0.6 0.75 0.5 1.0 0.02)) (map (fn (t) (crease el -1 t)) esteps))

; outer wing flicks (sharp, tapering out)
(gesture wingpen interior ink 0.280 (quote (q 0 0.95 0.3 0.8 1.0 0.0))
  (F (+ er 0.076) 0.004) (F (+ er 0.090) 0.010) (F (+ er 0.101) 0.017))
(gesture wingpen interior ink 0.281 (quote (q 0 0.95 0.3 0.8 1.0 0.0))
  (F (+ el -0.076) 0.004) (F (+ el -0.090) 0.010) (F (+ el -0.101) 0.017))

; ---- brows -----------------------------------------------------------------------
(def browR (list (F (+ er -0.090) 0.074) (F (+ er -0.052) 0.100)
  (F (+ er -0.006) 0.114) (F (+ er 0.046) 0.110) (F (+ er 0.096) 0.094)
  (F (+ er 0.132) 0.076)))
(def browL (list (F (+ el 0.090) 0.070) (F (+ el 0.052) 0.098)
  (F (+ el 0.006) 0.112) (F (+ el -0.046) 0.109) (F (+ el -0.096) 0.096)
  (F (+ el -0.132) 0.080)))
(gesture browpen interior ink 0.290 q-brow browR)
(gesture browpen interior ink 0.291 q-brow browL)

; ---- nose ------------------------------------------------------------------------
; under-tip base line + nostril commas
(gesture linepen interior ink 0.305 q-lash
  (F -0.050 -0.142) (F -0.028 -0.154) (F 0.000 -0.159) (F 0.028 -0.154) (F 0.050 -0.142))
(gesture finepen interior ink 0.306 q-lid
  (F 0.058 -0.146) (F 0.050 -0.153) (F 0.041 -0.154))
(gesture finepen interior ink 0.307 q-lid
  (F -0.058 -0.146) (F -0.050 -0.153) (F -0.041 -0.154))
; soft shadow under the tip
(def undersh (ribc (list (F -0.038 -0.166) (F 0.0 -0.174) (F 0.038 -0.166))
                   (list (* size 0.003) (* size 0.010) (* size 0.003))))
(fill (inter facefield undersh) (alpha skin-sh 0.65) 1.4 0.296 520 590 710 660)

; ---- lips ------------------------------------------------------------------------
(def upPts (list (F -0.076 -0.246) (F -0.056 -0.238) (F -0.032 -0.226) (F -0.013 -0.229)
                 (F 0.000 -0.234) (F 0.013 -0.229) (F 0.032 -0.226) (F 0.056 -0.238)
                 (F 0.076 -0.246)))
(def upRs (list (* size 0.002) (* size 0.008) (* size 0.011) (* size 0.010)
                (* size 0.009) (* size 0.010) (* size 0.011) (* size 0.008)
                (* size 0.002)))
(def lipU (ribc upPts upRs))
(fill lipU (alpha #b46b5c 1.0) 1.2 0.315 500 600 720 720)
(fill (inter lipU shadowR) (alpha lipsh 0.95) 1.2 0.316 500 600 720 720)

(def loPts (list (F -0.064 -0.251) (F -0.042 -0.256) (F -0.018 -0.261) (F 0.008 -0.262)
                 (F 0.032 -0.258) (F 0.052 -0.253) (F 0.064 -0.250)))
(def loRs (list (* size 0.002) (* size 0.009) (* size 0.014) (* size 0.015)
                (* size 0.013) (* size 0.009) (* size 0.002)))
(def lipL (ribc loPts loRs))
(fill lipL (alpha #d99c8c 1.0) 1.2 0.318 500 600 720 720)
(fill (inter lipL shadowR) (alpha lipsh 0.85) 1.2 0.319 500 600 720 720)

; mouth line (thick, confident) and corners
(gesture lippen interior ink 0.322 q-lash
  (F -0.082 -0.245) (F -0.054 -0.249) (F -0.026 -0.252) (F 0.000 -0.250)
  (F 0.026 -0.252) (F 0.054 -0.249) (F 0.082 -0.245))
(stroke-role interior ink 2.6 0.2 0.6 0.323 (F -0.082 -0.245) (F -0.088 -0.243))
(stroke-role interior ink 2.6 0.2 0.6 0.324 (F 0.082 -0.245) (F 0.088 -0.243))

; under-lip shadow and lower-lip highlight
(def lshadow (ribc (list (F -0.040 -0.296) (F 0.0 -0.302) (F 0.040 -0.296))
                   (list (* size 0.002) (* size 0.008) (* size 0.002))))
(fill (inter facefield lshadow) (alpha skin-dp 0.55) 1.4 0.326 500 660 720 720)
(stroke-role accent (alpha paper 0.72) (* size 0.0064) 0.05 0.75 0.328
  (F -0.034 -0.276) (F -0.010 -0.280) (F 0.012 -0.278))

; ---- ear (shadow side) -----------------------------------------------------------
(gesture linepen interior ink 0.335 q-lash
  (P 0.314 0.078 0.030) (P 0.302 0.052 0.042) (P 0.299 0.020 0.048)
  (P 0.304 -0.010 0.042) (P 0.314 -0.038 0.030))
(gesture finepen interior (alpha ink 0.62) 0.337 (quote (q 0 0.05 0.3 0.7 0.8 0.5 1.0 0.04))
  (P 0.326 0.048 0.036) (P 0.322 0.014 0.044) (P 0.328 -0.014 0.036))
(gesture finepen interior (alpha ink 0.5) 0.338 q-lid
  (P 0.316 -0.012 0.040) (P 0.324 -0.024 0.034))

; crimson stud in the earlobe
(def lobe (P 0.318 -0.045 0.030))
(patch accent crimson 0.345 (loop (vx lobe) (vy lobe) (* size 0.0105) (* size 0.0105)))
(stroke-role accent paper 2.2 0.1 0.6 0.346 (- (vx lobe) (* size 0.004)) (- (vy lobe) (* size 0.004)) (- (vx lobe) (* size 0.001)) (+ (vy lobe) (* size 0.001)))

; ---- two crimson claw marks on the shadow cheek -----------------------------------
(def scar-a (F 0.212 -0.112))
(gesture scarpen accent (alpha #c2412f 0.95) 0.350 (quote (q 0 0.2 0.3 0.92 0.6 0.8 1.0 0.10))
  (- (vx scar-a) (* size 0.030)) (- (vy scar-a) (* size 0.020))
  (- (vx scar-a) (* size 0.012)) (- (vy scar-a) (* size 0.002))
  (+ (vx scar-a) (* size 0.004)) (+ (vy scar-a) (* size 0.027)))
(gesture scarpen accent (alpha #c2412f 0.95) 0.352 (quote (q 0 0.2 0.3 0.92 0.6 0.8 1.0 0.10))
  (- (vx scar-a) (* size 0.008)) (- (vy scar-a) (* size 0.032))
  (+ (vx scar-a) (* size 0.008)) (- (vy scar-a) (* size 0.008))
  (+ (vx scar-a) (* size 0.024)) (+ (vy scar-a) (* size 0.016)))

; ============================================================================
;  LENS (proportion): one smooth map with Jacobian over the portrait group
; ============================================================================
(lens 595 560 300 360 widen lengthen 1.8)

; ============================================================================
;  POSTER FRAME + TYPOGRAPHY (rigid page layer, drawn above everything)
; ============================================================================
; frame: clipped-corner rectangle
(stroke-role accent ink 2.6 0 0 0.900 (vec 58 30) (vec 1132 30))
(stroke-role accent ink 2.6 0 0 0.900 (vec 58 30) (vec 30 58))
(stroke-role accent ink 2.6 0 0 0.900 (vec 1132 30) (vec 1160 58))
(stroke-role accent ink 2.6 0 0 0.900 (vec 1160 58) (vec 1160 1342))
(stroke-role accent ink 2.6 0 0 0.900 (vec 1160 1342) (vec 1132 1370))
(stroke-role accent ink 2.6 0 0 0.900 (vec 1132 1370) (vec 58 1370))
(stroke-role accent ink 2.6 0 0 0.900 (vec 58 1370) (vec 30 1342))
(stroke-role accent ink 2.6 0 0 0.900 (vec 30 1342) (vec 30 58))

; ---- tiny technical mono font (built from straight strokes) -----------------------
; glyph box: x 0..0.56, y 0..1 (top..baseline); one flat list per glyph
(def FONT (list
  (list 0 1 0.28 0  0.28 0 0.56 1  0.13 0.64 0.43 0.64)                               ; A
  (list 0 1 0 0  0 0 0.40 0  0.40 0 0.54 0.12  0.54 0.12 0.54 0.36  0.54 0.36 0.40 0.50  0 0.50 0.40 0.50  0.40 0.50 0.56 0.62  0.56 0.62 0.56 0.86  0.56 0.86 0.42 1  0.42 1 0 1) ; B
  (list 0.56 0.14 0.42 0  0.42 0 0.14 0  0.14 0 0 0.16  0 0.16 0 0.84  0 0.84 0.14 1  0.14 1 0.42 1  0.42 1 0.56 0.86) ; C
  (list 0 1 0 0  0 0 0.36 0  0.36 0 0.56 0.20  0.56 0.20 0.56 0.80  0.56 0.80 0.36 1  0.36 1 0 1) ; D
  (list 0.54 0 0 0  0 0 0 1  0 1 0.54 1  0 0.50 0.42 0.50)                            ; E
  (list 0.54 0 0 0  0 0 0 1  0 0.50 0.42 0.50)                                        ; F
  (list 0.56 0.14 0.42 0  0.42 0 0.14 0  0.14 0 0 0.16  0 0.16 0 0.84  0 0.84 0.14 1  0.14 1 0.42 1  0.42 1 0.56 0.86  0.56 0.86 0.56 0.54  0.56 0.54 0.32 0.54) ; G
  (list 0 0 0 1  0.56 0 0.56 1  0 0.50 0.56 0.50)                                     ; H
  (list 0.28 0 0.28 1  0.10 0 0.46 0  0.10 1 0.46 1)                                  ; I
  (list 0.50 0 0.50 0.82  0.50 0.82 0.36 1  0.36 1 0.14 1  0.14 1 0 0.82)             ; J
  (list 0 0 0 1  0.56 0 0.06 0.56  0.20 0.42 0.58 1)                                  ; K
  (list 0 0 0 1  0 1 0.54 1)                                                          ; L
  (list 0 1 0 0  0 0 0.28 0.62  0.28 0.62 0.56 0  0.56 0 0.56 1)                      ; M
  (list 0 1 0 0  0 0 0.56 1  0.56 1 0.56 0)                                           ; N
  (list 0.14 0 0.42 0  0.42 0 0.56 0.16  0.56 0.16 0.56 0.84  0.56 0.84 0.42 1  0.42 1 0.14 1  0.14 1 0 0.84  0 0.84 0 0.16  0 0.16 0.14 0) ; O
  (list 0 1 0 0  0 0 0.42 0  0.42 0 0.56 0.14  0.56 0.14 0.56 0.42  0.56 0.42 0.42 0.56  0.42 0.56 0 0.56) ; P
  (list 0.14 0 0.42 0  0.42 0 0.56 0.16  0.56 0.16 0.56 0.84  0.56 0.84 0.42 1  0.42 1 0.14 1  0.14 1 0 0.84  0 0.84 0 0.16  0 0.16 0.14 0  0.38 0.76 0.60 1.02) ; Q
  (list 0 1 0 0  0 0 0.42 0  0.42 0 0.56 0.14  0.56 0.14 0.56 0.42  0.56 0.42 0.42 0.56  0.42 0.56 0 0.56  0.28 0.56 0.56 1) ; R
  (list 0.56 0.14 0.42 0  0.42 0 0.14 0  0.14 0 0 0.14  0 0.14 0 0.36  0 0.36 0.14 0.50  0.14 0.50 0.42 0.50  0.42 0.50 0.56 0.64  0.56 0.64 0.56 0.86  0.56 0.86 0.42 1  0.42 1 0.14 1  0.14 1 0 0.86) ; S
  (list 0 0 0.56 0  0.28 0 0.28 1)                                                    ; T
  (list 0 0 0 0.84  0 0.84 0.14 1  0.14 1 0.42 1  0.42 1 0.56 0.84  0.56 0.84 0.56 0) ; U
  (list 0 0 0.28 1  0.28 1 0.56 0)                                                    ; V
  (list 0 0 0.12 1  0.12 1 0.28 0.40  0.28 0.40 0.44 1  0.44 1 0.56 0)               ; W
  (list 0 0 0.56 1  0.56 0 0 1)                                                       ; X
  (list 0 0 0.28 0.50  0.56 0 0.28 0.50  0.28 0.50 0.28 1)                            ; Y
  (list 0 0 0.56 0  0.56 0 0 1  0 1 0.56 1)                                           ; Z
  (list 0.14 0 0.42 0  0.42 0 0.56 0.16  0.56 0.16 0.56 0.84  0.56 0.84 0.42 1  0.42 1 0.14 1  0.14 1 0 0.84  0 0.84 0 0.16  0 0.16 0.14 0  0.28 0.46 0.28 0.54) ; 0
  (list 0.12 0.18 0.30 0  0.30 0 0.30 1  0.10 1 0.50 1)                               ; 1
  (list 0 0.14 0.14 0  0.14 0 0.42 0  0.42 0 0.56 0.14  0.56 0.14 0.56 0.36  0.56 0.36 0 1  0 1 0.56 1) ; 2
  (list 0 0.14 0.14 0  0.14 0 0.42 0  0.42 0 0.56 0.14  0.56 0.14 0.56 0.36  0.56 0.36 0.40 0.50  0.16 0.50 0.40 0.50  0.40 0.50 0.56 0.64  0.56 0.64 0.56 0.86  0.56 0.86 0.42 1  0.42 1 0.14 1  0.14 1 0 0.86) ; 3
  (list 0.44 1 0.44 0  0.44 0 0 0.66  0 0.66 0.58 0.66)                               ; 4
  (list 0.54 0 0.04 0  0.04 0 0 0.46  0 0.46 0.40 0.46  0.40 0.46 0.56 0.60  0.56 0.60 0.56 0.86  0.56 0.86 0.42 1  0.42 1 0.14 1  0.14 1 0 0.86) ; 5
  (list 0.50 0.06 0.36 0  0.36 0 0.14 0  0.14 0 0 0.16  0 0.16 0 0.84  0 0.84 0.14 1  0.14 1 0.42 1  0.42 1 0.56 0.84  0.56 0.84 0.56 0.62  0.56 0.62 0.42 0.48  0.42 0.48 0.14 0.48  0.14 0.48 0 0.62) ; 6
  (list 0 0 0.56 0  0.56 0 0.22 1)                                                     ; 7
  (list 0.14 0 0.42 0  0.42 0 0.56 0.14  0.56 0.14 0.56 0.36  0.56 0.36 0.42 0.50  0.42 0.50 0.14 0.50  0.14 0.50 0 0.36  0 0.36 0 0.14  0 0.14 0.14 0  0.14 0.50 0 0.64  0 0.64 0 0.86  0 0.86 0.14 1  0.14 1 0.42 1  0.42 1 0.56 0.86  0.56 0.86 0.56 0.64  0.56 0.64 0.42 0.50) ; 8
  (list 0.06 0.94 0.20 1  0.20 1 0.42 1  0.42 1 0.56 0.84  0.56 0.84 0.56 0.16  0.56 0.16 0.42 0  0.42 0 0.14 0  0.14 0 0 0.16  0 0.16 0 0.38  0 0.38 0.14 0.52  0.14 0.52 0.42 0.52  0.42 0.52 0.56 0.38) ; 9
  (list 0 1 0.50 0)                                                                   ; /
  (list 0.26 0.94 0.30 0.98)                                                          ; .
  (list 0.28 0.32 0.28 0.38  0.28 0.78 0.28 0.84)                                     ; :
  (list 0.06 0.5 0.5 0.5)                                                             ; -
  (list 0 0.5 0.56 0.5  0.36 0.28 0.56 0.5  0.36 0.72 0.56 0.5)                       ; >
  (list 0.28 0.24 0.28 0.76  0.03 0.5 0.53 0.5)                                       ; +
  (list)))                                                                             ; space

(defn tg (g x y h w col tau)
  (map (fn (i) (let ((s (* i 4)))
    (stroke-role accent col w 0 0 (+ tau (* 0.0004 i))
      (+ x (* (nth s g) h)) (+ y (* (nth (+ s 1) g) h))
      (+ x (* (nth (+ s 2) g) h)) (+ y (* (nth (+ s 3) g) h)))))
    (range 0 (/ (len g) 4) 1)))
(defn tw (codes x y h w col tau)
  (let ((adv (* h 0.78)))
    (map (fn (i) (tg (nth (nth i codes) FONT) (+ x (* i adv)) y h w col (+ tau (* 0.001 i))))
      (range 0 (len codes) 1))))
(defn twr (codes xr y h w col tau)
  (let ((n (len codes)) (adv (* h 0.78)))
    (tw codes (- xr (+ (* (- n 1) adv) (* h 0.56))) y h w col tau)))

; ---- header -------------------------------------------------------------------------
(patch accent redhot 0.910 (vec 62 56) (vec 78 56) (vec 78 72) (vec 62 72))
(stroke-role accent paper 2.4 0 0 0.911 (vec 66 68) (vec 74 60))
(tw (list 18 14 11 4 12 13 30 3) 90 55 19 3.2 ink 0.912)                      ; SOLEMN4D
(tw (list 3 17 0 22 8 13 6  42  2 14 12 15 8 11 4 17) 236 60 12.5 2.0 (alpha ink 0.78) 0.913) ; DRAWING COMPILER
(twr (list 15 11 0 19 4  42  26 35  42  36  42  18 4 17 8 4 18  42  0) 1128 59 12.5 2.0 ink 0.914) ; PLATE 09 / SERIES A
(stroke-role accent ink 1.8 0 0 0.915 (vec 60 92) (vec 1130 92))
(stroke-role accent redhot 3.6 0 0 0.916 (vec 60 92) (vec 190 92))
(map (fn (i) (let ((x (+ 60 (* i 46))))
  (stroke-role accent ink 1.2 0 0 (+ 0.917 (* i 0.0002)) (vec x 92) (vec x (+ 92 (if (= (frac (/ i 5)) 0.0) 10 6))))))
  (range 1 23 1))

; ---- left callout: criminal coefficient -----------------------------------------------
(twr (list 2 17 8 12 8 13 0 11) 226 398 14 2.3 redhot 0.930)
(twr (list 2 14 4 5 5 8 2 8 4 13 19) 226 419 11.5 1.9 ink 0.931)
(twr (list 26 34 30) 222 438 34 5.2 ink 0.932)
; meter: 10 cells
(map (fn (i) (let ((x (+ 88 (* i 12.4))))
  (if (< i 8)
    (fill (rect x 480 (+ x 9) 491) (if (= i 7) redhot ink) 1.0 (+ 0.934 (* i 0.0002)) x 480 (+ x 9) 491)
    (do
      (stroke-role accent ink 1.4 0 0 (+ 0.934 (* i 0.0002)) (vec x 480) (vec (+ x 9) 480))
      (stroke-role accent ink 1.4 0 0 (+ 0.934 (* i 0.0002)) (vec (+ x 9) 480) (vec (+ x 9) 491))
      (stroke-role accent ink 1.4 0 0 (+ 0.934 (* i 0.0002)) (vec (+ x 9) 491) (vec x 491))
      (stroke-role accent ink 1.4 0 0 (+ 0.934 (* i 0.0002)) (vec x 491) (vec x 480))))))
  (range 0 10 1))
(stroke-role accent ink 1.6 0 0 0.936 (vec 216 486) (vec 226 486))
(dot 228 486 3.0 redhot 0.937)

; ---- right callout: method -----------------------------------------------------------
(twr (list 3 17 0 22 13  42  13 14 19) 1128 202 14 2.3 ink 0.940)
(twr (list 18 0 12 15 11 4 3) 1128 223 14 2.3 redhot 0.941)
(twr (list 12 14 3 4 11  42  26 35 30  42  36  42  14 17 19 7 14) 1128 250 10.5 1.75 (alpha ink 0.78) 0.942)
(stroke-role accent ink 1.6 0 0 0.943 (vec 986 244) (vec 966 244) (vec 800 232))
(dot 800 232 3.2 ink 0.944)

; ---- display lettering: SUBJECT 09 ------------------------------------------------------
(def dq (quote (q 0 0.80 0.07 0.96 0.90 0.96 1.0 0.80)))
(defn dg (pts x y h w col tau)
  (gesture (pen w 0.88 1.0 0.0 0.0 1.0 0.42 0.003 0.0) accent col tau dq
    (map (fn (p) (vec (+ x (* (vx p) h)) (+ y (* (vy p) h)))) pts)))

(defn G-S (x y h w col tau)
  (dg (list (vec 0.60 0.17) (vec 0.48 0.04) (vec 0.29 0.00) (vec 0.11 0.05) (vec 0.03 0.20)
            (vec 0.11 0.34) (vec 0.31 0.44) (vec 0.51 0.54) (vec 0.60 0.68) (vec 0.54 0.86)
            (vec 0.38 0.97) (vec 0.17 0.98) (vec 0.00 0.83)) x y h w col tau))
(defn G-U (x y h w col tau)
  (dg (list (vec 0.03 0.00) (vec 0.03 0.58) (vec 0.10 0.82) (vec 0.31 0.97) (vec 0.51 0.86)
            (vec 0.60 0.62) (vec 0.60 0.00)) x y h w col tau))
(defn G-B (x y h w col tau)
  (let ((X (+ x (* 0.08 h))))
    (gesture (pen w 0.88 1.0 0.0 0.0 1.0 0.42 0.003 0.0) accent col tau dq (vec X (+ y (* 0.03 h))) (vec X (+ y (* 0.97 h))))
    (dg (list (vec 0.09 0.03) (vec 0.32 0.03) (vec 0.48 0.09) (vec 0.55 0.23) (vec 0.48 0.37) (vec 0.30 0.46) (vec 0.10 0.47)) x y h w col tau)
    (dg (list (vec 0.10 0.47) (vec 0.36 0.47) (vec 0.55 0.55) (vec 0.61 0.71) (vec 0.54 0.87) (vec 0.36 0.97) (vec 0.09 0.97)) x y h w col tau)))
(defn G-J (x y h w col tau)
  (dg (list (vec 0.50 0.00) (vec 0.50 0.70) (vec 0.43 0.89) (vec 0.25 0.99) (vec 0.10 0.94) (vec 0.00 0.78)) x y h w col tau))
(defn G-E (x y h w col tau)
  (let ((X (+ x (* 0.08 h))))
    (gesture (pen w 0.88 1.0 0.0 0.0 1.0 0.42 0.003 0.0) accent col tau dq (vec X (+ y (* 0.04 h))) (vec X (+ y (* 0.96 h))))
    (gesture (pen w 0.88 1.0 0.0 0.0 1.0 0.42 0.003 0.0) accent col tau dq (vec (+ x (* 0.06 h)) (+ y (* 0.04 h))) (vec (+ x (* 0.56 h)) (+ y (* 0.04 h))))
    (gesture (pen w 0.88 1.0 0.0 0.0 1.0 0.42 0.003 0.0) accent col tau dq (vec (+ x (* 0.08 h)) (+ y (* 0.49 h))) (vec (+ x (* 0.47 h)) (+ y (* 0.49 h))))
    (gesture (pen w 0.88 1.0 0.0 0.0 1.0 0.42 0.003 0.0) accent col tau dq (vec (+ x (* 0.06 h)) (+ y (* 0.96 h))) (vec (+ x (* 0.56 h)) (+ y (* 0.96 h))))))
(defn G-C (x y h w col tau)
  (dg (list (vec 0.60 0.19) (vec 0.46 0.05) (vec 0.28 0.00) (vec 0.11 0.07) (vec 0.02 0.25)
            (vec 0.02 0.68) (vec 0.10 0.87) (vec 0.28 0.98) (vec 0.47 0.95) (vec 0.62 0.81)) x y h w col tau))
(defn G-T (x y h w col tau)
  (gesture (pen w 0.88 1.0 0.0 0.0 1.0 0.42 0.003 0.0) accent col tau dq (vec (+ x (* 0.00 h)) (+ y (* 0.04 h))) (vec (+ x (* 0.64 h)) (+ y (* 0.04 h))))
  (gesture (pen w 0.88 1.0 0.0 0.0 1.0 0.42 0.003 0.0) accent col tau dq (vec (+ x (* 0.32 h)) (+ y (* 0.04 h))) (vec (+ x (* 0.32 h)) (+ y (* 0.97 h)))))
(defn G-0 (x y h w col tau)
  (dg (list (vec 0.31 0.00) (vec 0.50 0.08) (vec 0.60 0.28) (vec 0.60 0.72) (vec 0.50 0.92)
            (vec 0.31 1.00) (vec 0.12 0.92) (vec 0.02 0.72) (vec 0.02 0.28) (vec 0.12 0.08) (vec 0.31 0.00)) x y h w col tau))
(defn G-9 (x y h w col tau)
  (dg (list (vec 0.30 0.00) (vec 0.50 0.07) (vec 0.60 0.28) (vec 0.52 0.49) (vec 0.32 0.58)
            (vec 0.13 0.50) (vec 0.03 0.30) (vec 0.12 0.09) (vec 0.30 0.00)) x y h w col tau)
  (dg (list (vec 0.60 0.18) (vec 0.60 0.62) (vec 0.52 0.84) (vec 0.34 0.97) (vec 0.14 0.96) (vec 0.02 0.84)) x y h w col tau))

(defn place (gs x y h w col tau adv)
  (map (fn (i) ((nth i gs) (+ x (* i adv)) y h w col (+ tau (* 0.002 i)))) (range 0 (len gs) 1)))

(def TH 124)
(def TA (* TH 0.80))
(place (list G-S G-U G-B G-J G-E G-C G-T) 92 1186 TH 25.5 paper 0.950 TA)
(place (list G-0 G-9) (+ 92 (* TA 7.0) (* TH 0.30)) 1186 TH 25.5 redhot 0.970 TA)

; ---- footer strip ---------------------------------------------------------------------
(stroke-role accent (alpha paper 0.45) 1.4 0 0 0.975 (vec 92 1338) (vec 1010 1338))
(tw (list 5 14 17 12  42  40  42  15 17 14 9 4 2 19  42  40  42  18 4 11 4 2 19  42  40  42  7 0 13 3) 92 1348 11.5 1.9 (alpha paper 0.92) 0.976)
(twr (list 18 14 11 4 12 13 30 3  42  36  42  15 11 0 19 4  42  26 35) 1010 1348 11.5 1.9 (alpha paper 0.92) 0.977)

; registration ticks at frame corners
(stroke-role accent ink 1.6 0 0 0.985 (vec 44 106) (vec 44 96) (vec 54 96))
(stroke-role accent ink 1.6 0 0 0.986 (vec 1146 96) (vec 1156 96) (vec 1156 106))
(stroke-role accent ink 1.6 0 0 0.987 (vec 44 1294) (vec 44 1304) (vec 54 1304))
(stroke-role accent ink 1.6 0 0 0.988 (vec 1146 1304) (vec 1156 1304) (vec 1156 1294))
