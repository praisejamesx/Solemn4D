; ============================================================================
;  SOLEMN 4D — PLATE 09: "SUBJECT 09"  (authored in Ink, derived by engine)
;
;  Form -> Project -> Select -> Hand, plus authored graphic layers.
;
;  There is no head in Rust. This file IS the form (a posed volumetric model
;  written as a signed-distance expression) and the graphic design (disc,
;  paper silhouette, hair mass, jacket, authored line-art on the form).
;
;  F(x y) samples the front surface of the form at model (x,y) and projects
;  it, so lids, brows, lips and shadows hug the real relief and turn with it.
;  P(x y z) projects a raw model point (hair highlights, jacket panels).
;  K(x y) is a jacket panel point, set behind the neck like real cloth.
; ============================================================================

; @param yaw     0.30  -1.20  1.20
; @param pitch  -0.04  -0.55  0.55
; @param light  -0.75  -1.60  1.60
; @param size   480.0  300.0  540.0
; @param jaw     1.00   0.70  1.30
; @param nose    1.00   0.70  1.40
; @param mouth   1.00   0.70  1.40
; @param brow    1.00   0.60  1.40
; @param eye     1.00   0.70  1.30
; @param socket  0.055  0.02  0.10
; @param widen   0.00  -0.08  0.08
; @param lengthen 0.00  -0.08  0.08

(vgrad 0.00 #f8f4ec  0.55 #f4efe5  1.00 #eee8dc)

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

; ---- palette + pens -----------------------------------------------------------
(def ink      #15151a)
(def paper    #f6f0e4)
(def crimson  #b23a2e)
(def redhot   #c8402f)
(def softink  (alpha #15151a 0.78))
(def scar     (alpha #c2412f 0.92))

(def linepen  (pen (* size 0.0092) 0.20 0.70 22 8 0.96 0.72 0.06 0.02))
(def lippen   (pen (* size 0.0078) 0.20 0.66 24 8 0.96 0.72 0.05 0.02))
(def jawpen   (pen (* size 0.0082) 0.18 0.64 24 8 0.96 0.70 0.05 0.02))
(def browpen  (pen (* size 0.0128) 0.16 0.62 24 8 0.97 0.72 0.06 0.03))
(def finepen  (pen (* size 0.0048) 0.18 0.58 24 6 0.95 0.66 0.05 0.02))
(def hairhi   (pen (* size 0.0100) 0.10 0.55 30 6 0.95 0.60 0.04 0.02))
(def strandpen (pen (* size 0.0074) 0.08 0.50 30 6 0.95 0.60 0.04 0.02))
(def sheen    (alpha #f6f0e4 0.86))
(def jacketpen (pen (* size 0.0086) 0.12 0.60 26 7 0.96 0.62 0.05 0.02))
(def seamfine (pen (* size 0.0052) 0.14 0.58 26 6 0.95 0.60 0.05 0.02))
(def redpen   (pen (* size 0.0150) 0.10 0.58 30 8 0.97 0.66 0.05 0.02))
(def ringpen  (pen (* size 0.0082) 0.30 0.80 0 0 0.99 0.70 0.03 0.00))
(def gleampen (pen (* size 0.0100) 0.30 0.85 0 0 1.00 0.60 0.02 0.00))
(def scarpen  (pen (* size 0.0110) 0.06 0.50 34 9 0.90 0.75 0.06 0.04))

(def cxp (/ W 2))
(def cyp (* H 0.44))

; raw model point -> page
(defn P (x y z) (project head x y z yaw pitch size cxp cyp))
; front surface of the form at model (x y) -> page
(defn F (x y) (on head x y yaw pitch size cxp cyp))
; flat panel point at z = 0 -> page
(defn J (x y) (P x y 0.0))
; jacket panel, set behind the neck
(defn K (x y) (P x y -0.09))

; ============================================================================
;  GRAPHIC LAYER (Flat): disc, rings, paper silhouette, jacket, hair
; ============================================================================

; --- crimson disc + rings behind the head
(patch flat crimson 0.0020 (loop 595 560 300 96))
(gesture ringpen flat ink   0.0030 (quote (q 0 0.55  0.10 0.94  0.88 0.94  1.0 0.50)) (loop 595 560 314 128))
(gesture ringpen flat paper 0.0036 (quote (q 0 0.55  0.10 0.94  0.88 0.94  1.0 0.50)) (loop 595 560 268 96))

; --- derive the form. res 360 | crease 0 | hatch 0 | paper silhouette fill.
;     The fill is traced from the same silhouette as the contour stroke, so
;     the head and neck sit on paper and the contour hides the fill edge.
(derive head yaw pitch light size (/ W 2) (* H 0.44) 360 0 0 paper)

; --- jacket: black bust, sloping shoulders, tapering to a flat cropped base
(patch flat ink 0.0040
  (K -0.200 -0.665) (K -0.340 -0.740) (K -0.540 -0.820) (K -0.620 -0.895)
  (K -0.630 -0.930) (K -0.615 -1.020) (K -0.585 -1.110) (K -0.535 -1.185)
  (K -0.450 -1.230) (K -0.320 -1.250) (K -0.160 -1.256) (K 0.000 -1.258)
  (K 0.160 -1.256) (K 0.320 -1.250) (K 0.450 -1.230) (K 0.535 -1.185)
  (K 0.585 -1.110) (K 0.615 -1.020) (K 0.630 -0.930) (K 0.620 -0.895)
  (K 0.540 -0.820) (K 0.340 -0.740) (K 0.200 -0.665) (K 0.000 -0.800))

; --- hair: side-swept crop. Two long locks fall from a sharp left part and sweep
;     across the forehead to the right temple, each cutting back up steeply.
(patch flat ink 0.0060
  (F -0.300 0.130) (F -0.270 0.165) (F -0.230 0.195) (F -0.180 0.225)
  (F -0.130 0.245) (F -0.105 0.258)
  (F -0.085 0.215) (F -0.040 0.185) (F 0.000 0.160) (F 0.060 0.140)
  (F 0.105 0.125) (F 0.125 0.180)
  (F 0.160 0.160) (F 0.220 0.140) (F 0.270 0.125) (F 0.300 0.118)
  (F 0.315 0.160) (F 0.330 0.172)
  (P 0.385 0.165 0.030) (P 0.405 0.190 0.025)
  (P 0.420 0.280 0.010) (P 0.400 0.370 0.000)
  (P 0.340 0.450 -0.020) (P 0.250 0.500 -0.035)
  (P 0.160 0.518 -0.045) (P 0.060 0.512 -0.050)
  (P -0.060 0.500 -0.050) (P -0.180 0.470 -0.040)
  (P -0.280 0.420 -0.020) (P -0.330 0.350 0.010)
  (P -0.365 0.250 0.035) (P -0.375 0.160 0.050)
  (P -0.355 0.095 0.075))

; --- cast shadow under the jaw on the neck: its top edge is the jawline from the
;     left neck edge, under the chin, up to the jaw corner; the lower edge dips
;     further down on the shadow side.
(patch flat (alpha ink 0.12) 0.0100
  (P -0.110 -0.465 0.025) (P -0.020 -0.463 0.076) (P 0.034 -0.445 0.074)
  (P 0.086 -0.416 0.052) (P 0.122 -0.389 0.014) (P 0.140 -0.368 -0.033)
  (P 0.140 -0.355 -0.032) (P 0.140 -0.426 -0.038) (P 0.140 -0.499 -0.044)
  (P 0.128 -0.570 -0.004) (P 0.100 -0.612 0.030) (P 0.040 -0.628 0.058)
  (P -0.032 -0.620 0.060) (P -0.086 -0.592 0.036) (P -0.114 -0.548 0.010))

; ============================================================================
;  AUTHORED LINE-ART (Interior) — anchored to the form surface
; ============================================================================

(def q-lash (quote (q 0 0.18  0.18 0.95  0.62 0.90  1.0 0.08)))
(def q-lid  (quote (q 0 0.10  0.30 0.82  0.70 0.78  1.0 0.10)))
(def q-brow (quote (q 0 0.12  0.20 0.88  0.58 1.00  1.0 0.18)))
(def q-line (quote (q 0 0.14  0.30 0.85  0.74 0.80  1.0 0.10)))
(def q-fine (quote (q 0 0.06  0.36 0.82  1.0 0.04)))
(def q-flick (quote (q 0 0.50  0.26 1.0  1.0 0.05)))
(def q-even (quote (q 0 0.55  0.10 0.94  0.88 0.94  1.0 0.50)))
(def q-sheen (quote (q 0 0.05  0.30 0.90  0.65 0.86  1.0 0.04)))

(def er 0.130)
(def el (* -0.130))
(def steps (range 0 1.01 0.1))
(def eye-r (F er 0.007))
(def eye-l (F el 0.007))

; ---- eyes ---------------------------------------------------------------------
; irises: solid ink discs set UNDER the lids, so the lids crop them top and bottom
(patch interior ink 0.2620 (loop (vx eye-r) (+ (vy eye-r) (* size 0.006)) (* size 0.0250) (* size 0.0250)))
(patch interior ink 0.2630 (loop (vx eye-l) (+ (vy eye-l) (* size 0.006)) (* size 0.0250) (* size 0.0250)))

(defn lid-ru (t) (F (+ er (+ -0.062 (* 0.196 t))) (+ 0.007 (* 0.024 (sin (* 3.14159 t))) (* 0.011 t))))
(defn lid-rl (t) (F (+ er (+ -0.040 (* 0.142 t))) (+ 0.001 (* -0.010 (sin (* 3.14159 t))) (* 0.006 t))))
(defn lid-lu (t) (F (+ el (+ 0.062 (* -0.196 t))) (+ 0.007 (* 0.024 (sin (* 3.14159 t))) (* 0.011 t))))
(defn lid-ll (t) (F (+ el (+ 0.040 (* -0.142 t))) (+ 0.001 (* -0.010 (sin (* 3.14159 t))) (* 0.006 t))))

(gesture linepen interior ink 0.280 q-lash (map lid-ru steps))
(gesture finepen interior softink 0.300 q-lid (map lid-rl steps))
(gesture linepen interior ink 0.290 q-lash (map lid-lu steps))
(gesture finepen interior softink 0.310 q-lid (map lid-ll steps))

; short outer wings
(defn wing-r (t) (F (+ er (+ 0.128 (* 0.030 t))) (+ 0.018 (* 0.015 t))))
(defn wing-l (t) (F (+ el (+ -0.128 (* -0.030 t))) (+ 0.018 (* 0.015 t))))
(gesture finepen interior ink 0.332 q-flick (map wing-r (range 0 1.01 0.30)))
(gesture finepen interior ink 0.334 q-flick (map wing-l (range 0 1.01 0.30)))

; upper-lid crease
(defn crease-r (t) (F (+ er (+ -0.050 (* 0.165 t))) (+ 0.038 (* 0.014 (sin (* 3.14159 t))) (* 0.010 t))))
(defn crease-l (t) (F (+ el (+ 0.050 (* -0.165 t))) (+ 0.038 (* 0.014 (sin (* 3.14159 t))) (* 0.010 t))))
(gesture finepen interior softink 0.340 q-fine (map crease-r (range 0 1.01 0.12)))
(gesture finepen interior softink 0.345 q-fine (map crease-l (range 0 1.01 0.12)))

; ---- brows ----------------------------------------------------------------------
(defn brow-r (t) (F (+ er (+ -0.075 (* 0.230 t))) (+ 0.088 (* 0.010 (sin (* 3.14159 t))) (* 0.020 t))))
(defn brow-l (t) (F (+ el (+ 0.075 (* -0.230 t))) (+ 0.088 (* 0.010 (sin (* 3.14159 t))) (* 0.020 t))))
(gesture browpen interior ink 0.26 q-brow (map brow-r (range 0 1.01 0.12)))
(gesture browpen interior ink 0.27 q-brow (map brow-l (range 0 1.01 0.12)))

; ---- nose ------------------------------------------------------------------------
; bridge shadow on the shadow side
(defn bridgesh (t) (F (+ 0.026 (* 0.002 t)) (+ 0.060 (* -0.150 t))))
(gesture finepen interior softink 0.38 q-fine (map bridgesh (range 0 1.01 0.14)))

; nose base: a small U under the tip
(defn nosebase (t) (F (+ -0.046 (* 0.092 t)) (* nose (+ -0.140 (* -0.016 (sin (* 3.14159 t)))))))
(gesture linepen interior ink 0.36 q-line (map nosebase (range 0 1.01 0.1)))

; ---- lips ------------------------------------------------------------------------
(defn lipline (t) (F (+ (* mouth (+ -0.086 (* 0.172 t)))) (+ -0.247 (* -0.004 (sin (* 3.14159 t))))))
(gesture lippen interior ink 0.42 q-line (map lipline (range 0 1.01 0.09)))

(defn upline (t) (F (+ (* mouth (+ -0.072 (* 0.144 t)))) (+ -0.247 (* 0.017 (sin (* 3.14159 t))) (* 0.007 (* (sin (* 6.28318 t)) (sin (* 6.28318 t)))))))
(gesture finepen interior (alpha ink 0.66) 0.43 q-fine (map upline (range 0 1.01 0.12)))

(defn lolow (t) (F (+ (* mouth (+ -0.050 (* 0.100 t)))) (+ -0.290 (* 0.008 (sin (* 3.14159 t))))))
(gesture finepen interior (alpha ink 0.52) 0.44 q-fine (map lolow (range 0 1.01 0.12)))

; ---- jaw / cheek accent ------------------------------------------------------------
; jaw underline: follows the top edge of the cast shadow from chin to jaw corner
(gesture jawpen interior (alpha ink 0.78) 0.452 q-line (P -0.020 -0.463 0.076) (P 0.034 -0.445 0.074) (P 0.086 -0.416 0.052) (P 0.122 -0.389 0.014) (P 0.140 -0.368 -0.033))

; ---- ear: helix arc along the projected ear silhouette, then the inner fold ------
(defn ear-p (k) (let ((th (* (+ 85 (* 185 k)) 0.017453)))
  (P (+ 0.322 (* 0.034 (- (* (cos th) 0.922) (* (sin th) 0.0088))))
     (+ 0.020 (* 0.078 (* (sin th) 0.999)))
     (+ 0.026 (* 0.046 (- (* (cos th) -0.386) (* (sin th) 0.0209)))))))
(gesture linepen interior ink 0.475 q-line (map ear-p (range 0 1.01 0.08)))
(gesture finepen interior softink 0.485 q-fine (P 0.312 0.055 0.035) (P 0.308 0.030 0.045) (P 0.310 0.000 0.042) (P 0.314 -0.030 0.035))

; ============================================================================
;  ACCENTS (top layer): glints, nostrils, sheen, jacket seams, scar
; ============================================================================

; glints inside the dark irises
(gesture gleampen accent paper 0.205 q-even (- (vx eye-r) (* size 0.010)) (- (vy eye-r) (* size 0.008)) (- (vx eye-r) (* size 0.010)) (- (vy eye-r) (* size 0.002)))
(gesture gleampen accent paper 0.215 q-even (- (vx eye-l) (* size 0.010)) (- (vy eye-l) (* size 0.008)) (- (vx eye-l) (* size 0.010)) (- (vy eye-l) (* size 0.002)))

; nostril commas
(defn nos-r (t) (F (+ 0.050 (* -0.016 t)) (+ (* nose -0.150) (* 0.008 (sin (* 3.14159 t))))))
(defn nos-l (t) (F (+ -0.050 (* 0.016 t)) (+ (* nose -0.150) (* 0.008 (sin (* 3.14159 t))))))
(gesture finepen accent ink 0.37 q-flick (map nos-r (range 0 1.01 0.34)))
(gesture finepen accent ink 0.375 q-flick (map nos-l (range 0 1.01 0.34)))

; mouth corners
(def mc-r (F (* mouth 0.088) -0.247))
(def mc-l (F (* mouth -0.088) -0.247))
(gesture finepen accent ink 0.447 q-flick (- (vx mc-r) (* size 0.008)) (- (vy mc-r) (* size 0.005)) (+ (vx mc-r) (* size 0.004)) (+ (vy mc-r) (* size 0.002)))
(gesture finepen accent ink 0.449 q-flick (- (vx mc-l) (* size 0.004)) (- (vy mc-l) (* size 0.002)) (+ (vx mc-l) (* size 0.008)) (+ (vy mc-l) (* size 0.005)))

; hair sheen: paper strokes over the ink mass, following the sweep
(gesture hairhi accent sheen 0.72 q-sheen (P -0.290 0.290 0.020) (P -0.220 0.380 0.000) (P -0.150 0.440 -0.020))
(gesture hairhi accent sheen 0.73 q-sheen (P -0.230 0.360 0.010) (P -0.090 0.450 -0.010) (P 0.040 0.480 -0.020))
(gesture hairhi accent sheen 0.74 q-sheen (P 0.150 0.440 -0.010) (P 0.260 0.370 -0.010) (P 0.350 0.270 0.005))
(gesture strandpen accent sheen 0.75 q-sheen (P -0.070 0.370 0.030) (P 0.020 0.415 0.010))
; gap between the two locks, a strand flowing down to the hem, and the part line
(gesture strandpen accent sheen 0.78 q-flick (F 0.125 0.180) (P 0.150 0.235 0.270) (P 0.185 0.275 0.230))
(gesture strandpen accent sheen 0.79 q-sheen (P 0.080 0.420 -0.010) (P 0.170 0.330 0.070) (F 0.230 0.200))
(gesture strandpen accent (alpha paper 0.84) 0.81 q-flick (F -0.105 0.258) (P -0.085 0.320 0.160) (P -0.045 0.375 0.120))

; crimson stud in the earlobe (a small, deliberate colour accent)
(def lobe (P 0.318 -0.045 0.030))
(patch accent crimson 0.49 (loop (vx lobe) (vy lobe) (* size 0.0090) (* size 0.0090)))
(gesture gleampen accent paper 0.492 q-even (- (vx lobe) (* size 0.0025)) (- (vy lobe) (* size 0.0025)) (- (vx lobe) (* size 0.0025)) (+ (vy lobe) (* size 0.0005)))

; jacket: V seam, centre seam, shoulder seam, red stripe
(gesture jacketpen accent paper 0.70 q-line (K -0.165 -0.720) (K 0.000 -0.845) (K 0.165 -0.720))
(gesture seamfine accent paper 0.71 q-fine (K 0.000 -0.845) (K 0.000 -1.235))
(gesture seamfine accent paper 0.72 q-fine (K -0.310 -0.755) (K -0.545 -0.895))
(gesture redpen accent redhot 0.73 q-even (K 0.280 -0.790) (K 0.540 -0.885))

; ---- two crimson claw marks on the shadow cheek -----------------------------------
(def scar-a (F 0.212 -0.115))
(gesture scarpen accent scar 0.94 q-flick (- (vx scar-a) (* size 0.028)) (- (vy scar-a) (* size 0.018)) (+ (vx scar-a) (* size 0.004)) (+ (vy scar-a) (* size 0.026)))
(gesture scarpen accent scar 0.945 q-flick (- (vx scar-a) (* size 0.010)) (- (vy scar-a) (* size 0.028)) (+ (vx scar-a) (* size 0.022)) (+ (vy scar-a) (* size 0.016)))

; ============================================================================
;  LENS (proportion): one smooth map with Jacobian over every mark above
; ============================================================================
; (lens cx cy rx ry sx sy reach): inside the ellipse the page is scaled about
; the centre by (1+sx, 1+sy); a C1 smoothstep ring eases back to identity at
; reach x radius. It runs last, so the derived silhouette, paper fill, hair,
; jacket and authored line-art all pass through the same map and stay
; registered; stroke widths follow sqrt(|det J|). widen = lengthen = 0 is the
; exact identity (no-op).
(lens 595 600 250 320 widen lengthen 1.8)
