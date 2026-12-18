; ============================================================================
;  SOLEMN 4D — FORM STUDY: HEAD (authored in Ink, derived by the engine)
;
;  There is no head in Rust. This file IS the form: a posed volumetric model
;  written as a signed-distance expression over a small primitive set
;  (sphere, ellipsoid, capsule, half-space; smooth union / cut / intersection,
;  mirror, translate, rotate). The engine projects it through the camera,
;  selects silhouette / occlusion / crease curves, and hands each curve to the
;  gesture pen. Turn the head with yaw/pitch: the drawing re-derives. Change
;  the jaw: only the curves that depend on the jaw move.
;
;  The sliders below are plain Ink values. Redraw the anatomy, author a robot,
;  a skull, a helmet — the engine has no opinion.
; ============================================================================

; @param yaw     0.30  -1.20  1.20
; @param pitch  -0.04  -0.55  0.55
; @param light  -0.75  -1.60  1.60
; @param size   430.0  300.0  560.0
; @param jaw     1.00   0.70  1.30
; @param nose    1.00   0.70  1.40
; @param mouth   1.00   0.70  1.40
; @param brow    1.00   0.60  1.40
; @param eye     1.00   0.70  1.30
; @param socket  0.098  0.05  0.13

(vgrad 0.00 #f8f4ec  0.55 #f4efe5  1.00 #eee8dc)

; ---- tagged-list constructors for the form algebra --------------------------
(defn sph (x y z r) (list (quote sphere) x y z r))
(defn ell (x y z rx ry rz) (list (quote ellipsoid) x y z rx ry rz))
(defn cap (ax ay az bx by bz r) (list (quote capsule) ax ay az bx by bz r))
(defn half (nx ny nz d) (list (quote half) nx ny nz d))
(defn su (k a b) (list (quote smooth) k a b))
(defn cu (a b) (list (quote sub) a b))
(defn scu (k a b) (list (quote smooth-sub) a b k))
(defn intr (a b) (list (quote inter) a b))
(defn mx (a) (list (quote mirror-x) a))

; ---- smoother organic helpers ------------------------------------------------
(defn lsu (a b) (su 0.025 a b))       ; very soft union
(defn msu (a b) (su 0.045 a b))       ; medium union
(defn hsu (a b) (su 0.07 a b))        ; hard union
(defn scu2 (a b) (scu 0.015 a b))     ; soft cut

; ---- model space: +y up, +z toward camera, head ≈ 1.0 unit tall ------------
(def cranium  (ell 0 0.14 -0.02 0.345 0.375 0.375))
(def face     (ell 0 -0.14 0.08 0.295 0.335 0.30))
(def jawmass  (ell 0 -0.27 0.10 (* 0.255 jaw) 0.21 0.25))
(def chin     (sph 0 -0.44 0.21 0.075))
(def cheeks   (mx (sph 0.255 -0.09 0.19 0.105)))
(def browridge (cap -0.205 (* 0.055 brow) 0.30 0.205 (* 0.055 brow) 0.30 0.052))
(def sockets  (mx (sph 0.152 0.005 0.295 (* 0.098 eye))))
(def eyeballs (mx (sph 0.152 0.005 0.256 0.070)))

; ---- smoother eyelids: tapered ellipsoid caps, not hard sphere cuts ----------
(def lid-up   (mx (intr (ell 0.152 0.018 0.258 0.083 0.045 0.083) (half 0 -1 0 -0.022))))
(def lid-lo   (mx (intr (ell 0.152 -0.012 0.258 0.080 0.040 0.080) (half 0 1 0 -0.022))))

(def bridge   (cap 0 0.07 0.31 0 (* -0.11 nose) 0.385 0.042))
(def tip      (sph 0 (* -0.150 nose) 0.415 0.050))
(def wings    (mx (sph 0.052 (* -0.160 nose) 0.372 0.030)))

; ---- organic mouth: ellipsoid lips with smooth cut, not hard capsules --------
(def upperlip (ell 0 -0.238 0.365 (* 0.095 mouth) 0.032 0.035))
(def lowerlip (ell 0 -0.296 0.355 (* 0.095 mouth) 0.040 0.040))
(def mouthcut (ell 0 -0.266 0.375 (* 0.105 mouth) 0.010 0.070))

(def ears     (mx (ell 0.360 -0.02 -0.01 0.028 0.078 0.048)))
(def neck     (cap 0 -0.42 -0.05 0 -0.68 -0.08 0.13))
(def bust     (ell 0 -0.88 -0.05 0.56 0.20 0.27))
(def hair     (intr (ell 0 0.16 -0.02 0.385 0.40 0.40) (half 0 1 -0.35 0.0)))

; ---- assembly: each step folds one more part into the form -----------------
(def h (su 0.10 cranium face))
(def h (su 0.08 h jawmass))
(def h (su 0.055 h (su 0.05 chin cheeks)))
(def h (su 0.045 h browridge))
(def h (scu 0.035 h sockets))
(def h (su 0.012 h eyeballs))
(def h (lsu h lid-up))      ; very soft: lids follow the sphere
(def h (lsu h lid-lo))
(def h (su 0.035 h bridge))
(def h (su 0.030 h (su 0.025 tip wings)))
(def h (msu h (msu upperlip lowerlip)))  ; lips merge softly
(def h (scu2 h mouthcut))   ; soft cut for mouth opening
(def h (su 0.030 h ears))
(def h (su 0.060 h neck))
(def h (su 0.090 h bust))
(def h (su 0.020 h hair))
(def head h)

; ---- project → select → hand ------------------------------------------------
(derive head yaw pitch light size (/ W 2) (* H 0.44) 300)

; ---- surface-anchored ink (on the form, so it turns with the head) ----------
(def ink       #15151a)
(def scar      (alpha #a8392a 0.92))
(def dotpen    (pen (* size 0.044) 0.30 0.80 0 0 0.99 0.70 0.04 0.00))
(def gleampen  (pen (* size 0.017) 0.30 0.85 0 0 1.00 0.60 0.02 0.00))
(def scarpen   (pen (* size 0.014) 0.06 0.50 34 9 0.90 0.75 0.06 0.04))
(def even      (quote (q 0 0.55  0.10 0.94  0.88 0.94  1.0 0.50)))
(def flick     (quote (q 0 0.50  0.26 1.0   1.0 0.03)))

(def cxp (/ W 2))
(def cyp (* H 0.44))

; pupils, glints, nostrils, one crimson scar — anchored on the surface
(def eye-r (project head 0.152 0.001 0.326 yaw pitch size cxp cyp))
(def eye-l (project head -0.152 0.001 0.326 yaw pitch size cxp cyp))
(def nos-r (project head 0.052 -0.158 0.394 yaw pitch size cxp cyp))
(def nos-l (project head -0.052 -0.158 0.394 yaw pitch size cxp cyp))

(gesture dotpen accent ink 0.90 even (vx eye-r) (- (vy eye-r) (* size 0.008)) (vx eye-r) (+ (vy eye-r) (* size 0.008)))
(gesture dotpen accent ink 0.90 even (vx eye-l) (- (vy eye-l) (* size 0.008)) (vx eye-l) (+ (vy eye-l) (* size 0.008)))
(gesture gleampen accent #f7f1e4 0.905 even (- (vx eye-r) (* size 0.016)) (- (vy eye-r) (* size 0.017)) (- (vx eye-r) (* size 0.016)) (- (vy eye-r) (* size 0.008)))
(gesture gleampen accent #f7f1e4 0.905 even (- (vx eye-l) (* size 0.016)) (- (vy eye-l) (* size 0.017)) (- (vx eye-l) (* size 0.016)) (- (vy eye-l) (* size 0.008)))
(gesture dotpen accent ink 0.91 flick (- (vx nos-r) (* size 0.022)) (- (vy nos-r) (* size 0.004)) (+ (vx nos-r) (* size 0.004)) (+ (vy nos-r) (* size 0.009)))
(gesture dotpen accent ink 0.91 flick (- (vx nos-l) (* size 0.022)) (- (vy nos-l) (* size 0.004)) (+ (vx nos-l) (* size 0.004)) (+ (vy nos-l) (* size 0.009)))

(def scar-a (project head 0.235 -0.145 0.300 yaw pitch size cxp cyp))
(gesture scarpen accent scar 0.94 flick (- (vx scar-a) (* size 0.030)) (- (vy scar-a) (* size 0.022)) (+ (vx scar-a) (* size 0.010)) (+ (vy scar-a) (* size 0.030)))
(gesture scarpen accent scar 0.945 flick (- (vx scar-a) (* size 0.012)) (+ (vy scar-a) (* size 0.012)) (+ (vx scar-a) (* size 0.028)) (- (vy scar-a) (* size 0.002)))
