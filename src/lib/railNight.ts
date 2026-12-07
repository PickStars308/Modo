export const railNight = {
  cameraDrop: 60,
  cameraSwayX: 11, // 镜头左右晃动幅度，单位为场景像素
  cameraSwayY: 5,  // 镜头上下晃动幅度
  mountainHeight: 20,
  farTrees: 310,
  nearTrees: 28,
  trainSpeed: 375,
  minCoaches: 10,
  maxCoaches: 20,
  fireworkPeriod: 5,
  fireworksPerRound: 20, // 每轮随机发射的枚数，0 为关闭
  sparksPerFirework: 52, // 每枚烟花炸开时的火花条数
  launchTime: 1.5,
  bloomTime: 2.3,
};

const width = 1200, height = 700, trackY = 456;
const tau = Math.PI * 2;
type Brush = CanvasRenderingContext2D;

function ellipse(c: Brush, x: number, y: number, rx: number, ry: number, color: string) {
  c.fillStyle = color;
  c.beginPath();
  c.ellipse(x, y, rx, ry, 0, 0, tau);
  c.fill();
}

function layer(draw: (c: Brush) => void) {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const c = canvas.getContext('2d')!;
  draw(c);
  return canvas;
}

function pine(c: Brush, x: number, y: number, size: number, color: string) {
  c.save();
  c.translate(x, y);
  c.scale(size, size);
  c.fillStyle = '#101e29';
  c.fillRect(-2, -32, 4, 32);
  c.fillStyle = color;
  for (let tier = 0; tier < 4; tier++) {
    const tip = -94 + tier * 16, spread = 10 + tier * 4;
    c.beginPath();
    c.moveTo(0, tip);
    c.lineTo(spread, tip + 37);
    c.quadraticCurveTo(0, tip + 43, -spread, tip + 37);
    c.fill();
  }
  c.restore();
}

export function createRailNightRenderer() {
  // Stable placements keep the preview and the playback scene consistent.
  let seed = 134;
  function random() {
    seed = seed * 16807 % 2147483647;
    return seed / 2147483647;
  }
  const cfg = railNight;
  const sky = layer(c => {
    const gradient = c.createLinearGradient(0, 0, 0, trackY);
    gradient.addColorStop(0, '#071027');
    gradient.addColorStop(.6, '#303653');
    gradient.addColorStop(1, '#685069');
    c.fillStyle = gradient;
    c.fillRect(0, 0, width, height);
    for (let i = 0; i < 130; i++) {
      ellipse(c, random()*width, random()*320, 1, 1, '#dbe8ff99');
    }
  });
  const forest = layer(c => {
    const ridge = 310 + cfg.cameraDrop;
    c.fillStyle = '#39435c';
    c.beginPath();
    c.moveTo(0, height);
    for (let x = 0; x <= width; x += 4) {
      c.lineTo(x, ridge - cfg.mountainHeight * (1 + Math.sin(x/88)*.55 + Math.cos(x/47)*.25));
    }
    c.lineTo(width, height);
    c.fill();
    const ground = c.createLinearGradient(0, ridge, 0, height);
    ground.addColorStop(0, '#30444f');
    ground.addColorStop(1, '#101f2d');
    c.fillStyle = ground;
    c.fillRect(0, ridge, width, height-ridge);
    for (let i = 0; i < cfg.farTrees; i++) {
      const depth = i / cfg.farTrees;
      pine(c, random()*(width+60)-30, 325+depth*117+cfg.cameraDrop*.5,
        .24 + depth*.5 + random()*.18, depth < .5 ? '#273e4b' : '#182e39');
    }
    c.fillStyle = '#262e35';
    c.fillRect(0, trackY-10, width, 23);
    c.fillStyle = '#66554c';
    for (let x = 0; x < width; x += 15) c.fillRect(x, trackY-9, 5, 20);
    c.fillStyle = '#9ba6ae';
    for (const offset of [-6, 6]) c.fillRect(0, trackY+offset, width, 2);
  });
  const foreground = layer(c => {
    for (let i = 0; i < cfg.nearTrees; i++) {
      const size = .85 + random()*.55;
      const top = trackY + (i < 7 ? 5+random()*9 : 75+random()*150) - cfg.cameraDrop;
      pine(c, (i < 7 ? (i+.35)*width/7 : random()*width), top+94*size, size, '#0c202a');
    }
  });
  const train = layer(c => {
    c.translate(12, 64);
    c.fillStyle = '#334759';
    c.fillRect(0,-32,92,29);
    c.fillStyle = '#81939f';
    c.fillRect(0,-35,92,4);
    c.fillStyle = '#c58d69';
    c.fillRect(0,-9,92,2);
    for (let j=0;j<7;j++) {
      c.fillStyle = j%3 ? '#f2c78b' : '#ba9979';
      c.fillRect(5+j*12,-26,8,11);
    }
    for (const dx of [15,77]) ellipse(c,dx,0,5,5,'#131c25');
    c.fillStyle = '#425666';
    c.fillRect(392,-38,32,35);
    c.fillRect(422,-28,65,23);
    c.fillStyle = '#99a6ad';
    c.fillRect(389,-40,38,4);
    c.fillStyle = '#f5d49b';
    c.fillRect(398,-32,16,14);
    c.fillStyle = '#526272';
    c.fillRect(459,-49,10,23);
    c.fillRect(455,-55,18,7);
    c.fillStyle = '#c49d7d';
    c.fillRect(455,-56,18,2);
    for (const x of [404,426,448,474]) {
      ellipse(c,x,-1,8,8,'#87939b');
      ellipse(c,x,-1,6,6,'#192531');
    }
    c.fillStyle = '#c8aa91';
    c.fillRect(404,-1,45,2);
    const beam = c.createLinearGradient(487,0,630,0);
    beam.addColorStop(0,'#ffe2ab99'); beam.addColorStop(1,'#ffe2ab00');
    c.fillStyle = beam;
    c.beginPath(); c.moveTo(487,-20); c.lineTo(630,-38); c.lineTo(630,6); c.fill();
    ellipse(c,487,-20,4,4,'#fff0c3');
  });

  const coachSpacing = 98;
  function randomCoachCount() {
    return cfg.minCoaches + Math.floor(Math.random() * (cfg.maxCoaches - cfg.minCoaches + 1));
  }
  let coachCount = randomCoachCount();
  let distanceAtEntry = -820;
  const colors = ['#ffc79a','#b5ceff','#ffb5bc'];
  type Spark = { vx: number; vy: number; life: number; size: number };
  const rounds = new Map<number, {
    start: number; x: number; y: number; drift: number; color: string; sparks: Spark[];
  }[]>();

  function fireworks(c: Brush, time: number) {
    if (cfg.fireworkPeriod <= 0 || cfg.fireworksPerRound <= 0) return;
    const first = Math.floor((time - cfg.launchTime - cfg.bloomTime) / cfg.fireworkPeriod);
    const last = Math.floor(time / cfg.fireworkPeriod);
    for (const round of rounds.keys()) {
      if (round < first || round > last) rounds.delete(round);
    }
    for (let round = first; round <= last; round++) {
      if (rounds.has(round)) continue;
      rounds.set(round, Array.from({ length: cfg.fireworksPerRound }, () => ({
        start: (round + Math.random()) * cfg.fireworkPeriod,
        x: 55 + Math.random() * (width - 110),
        y: 65 + Math.random() * 150,
        drift: (Math.random() - .5) * 65,
        color: colors[Math.floor(Math.random() * colors.length)],
        sparks: Array.from({ length: cfg.sparksPerFirework }, () => {
          const angle = Math.random() * tau;
          const speed = 25 + Math.random() * 100;
          return {
            vx: Math.cos(angle) * speed,
            vy: Math.sin(angle) * speed,
            life: cfg.bloomTime * (.38 + Math.random() * .62),
            size: .65 + Math.random() * 1.25,
          };
        }),
      })));
    }
    c.save();
    c.globalCompositeOperation = 'lighter';
    for (const events of rounds.values()) {
      for (const { start, x, y, drift, color, sparks } of events) {
        const phase = time - start;
        if (phase < 0) continue;
        if (phase < cfg.launchTime) {
          const t = phase / cfg.launchTime;
          for (let step = 12; step >= 0; step--) {
            const p = t - step * .011;
            if (p < 0) continue;
            c.globalAlpha = (1 - step / 13) ** 2;
            const radius = 2 - step * .1;
            ellipse(c, x - drift * (1 - p), y + (335 - y) * (1 - p) ** 1.5,
              radius, radius, step === 0 ? '#fff1ce' : color);
          }
        } else if (phase < cfg.launchTime+cfg.bloomTime) {
          const age = phase - cfg.launchTime;
          c.fillStyle = color;
          for (const spark of sparks) {
            const remaining = 1 - age / spark.life;
            if (remaining <= 0) continue;
            for (let trail = 3; trail >= 0; trail--) {
              const t = Math.max(0, age - trail * .035);
              const travel = (1 - Math.exp(-1.8 * t)) / 1.8;
              const size = spark.size * (.45 + .55 * remaining);
              c.globalAlpha = remaining ** 1.25 * (1 - trail / 4);
              c.fillRect(x + spark.vx * travel, y + spark.vy * travel + 19 * t ** 2, size, size);
            }
          }
        }
      }
    }
    c.restore();
  }
  return (c: Brush, time: number, cameraMotion = true) => {
    const swayX = cameraMotion ? Math.abs(cfg.cameraSwayX) : 0;
    const swayY = cameraMotion ? Math.abs(cfg.cameraSwayY) : 0;
    // Keep enough of the scene beyond each edge to cover the full camera movement.
    const scale = Math.max(c.canvas.width / (width - 2 * swayX), c.canvas.height / (height - 2 * swayY));
    const shiftX = Math.sin(time * 1.45) * swayX;
    const shiftY = Math.sin(time * 2.05) * swayY;
    c.setTransform(scale, 0, 0, scale,
      (c.canvas.width - width * scale) / 2 + shiftX * scale,
      (c.canvas.height - height * scale) / 2 + shiftY * scale);
    c.drawImage(sky,0,0);
    fireworks(c,time);
    c.drawImage(forest,0,0);
    const distance = time * cfg.trainSpeed;
    // Start the next pass after the last coach and its wheels have cleared the frame.
    while (distance - distanceAtEntry >= width + 258 + coachCount * coachSpacing) {
      distanceAtEntry += width + 258 + coachCount * coachSpacing;
      coachCount = randomCoachCount();
    }
    const engineX = distance - distanceAtEntry - 258;
    for (let i = 1; i <= coachCount; i++) {
      const coachX = engineX - i * coachSpacing;
      if (coachX + coachSpacing > 0 && coachX < width) {
        c.drawImage(train,12,0,coachSpacing,76,coachX,trackY-64,coachSpacing,76);
      }
    }
    c.drawImage(train,400,0,248,76,engineX-4,trackY-64,248,76);
    for (let i=0;i<9;i++) {
      const age=(time/.98+i/9)%1;
      const px=engineX+72-age*145, py=trackY-57-age*49;
      const radius=5+age*27;
      const smoke=c.createRadialGradient(px,py,0,px,py,radius);
      smoke.addColorStop(0,`rgba(221,229,239,${.76*(1-age)})`);
      smoke.addColorStop(1,'rgba(182,195,212,0)');
      c.fillStyle=smoke;
      c.fillRect(px-radius,py-radius,2*radius,2*radius);
    }
    c.drawImage(foreground,0,0);
  };
}
