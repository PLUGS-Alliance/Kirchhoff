// The feeder on a GPU: one feeder to a block of threads, one home to a thread. Rattle has no GPU target, so this is
// written twice, here and in `scale/feeder/src/home.rs`, and the digests are what hold the two together.
//
//   feeder CASE SECONDS FEEDERS [matrix]      whole numbers: prints each feeder's digest
//   feeder CASE SECONDS FEEDERS float         the control in floating point: prints each feeder's hash
//
// Loads are summed with atomic adds in whatever order the threads arrive. That is safe only because they are whole
// numbers. Voltages come from a walk down the wires, or from the whole matrix.
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>
#include <chrono>
#include <cuda_runtime.h>

typedef long long i64;
typedef unsigned long long u64;

enum { MINUTES = 1440, M = 7, P = 9, S = 16, C = 48, FRONT = 5 };
enum { TO, SUN, HP_HEAT, HP_DRAW, LOAD, HOT, PEAK };
enum { KEY, HP_SIZE, SET, LOAD_SCALE, PV_W, BAT_J, BAT_W, PLUG_J, PLUG_W };
enum { AIR, MASS, TANK, SOC, PLUG, HP_ON, HP_LEFT, WH_ON, OVER, AWAY, DRAWN, TAP, JOULES, TRIPS, WATTS, VARS };
enum { BAND, HP_WAIT, AIR_OUT, AIR_MASS, AIR_QA, AIR_QM, MASS_OUT, MASS_AIR, MASS_QA, MASS_QM, TANK_LOSS, TANK_GAIN,
       TANK_DRAW, TANK_ROOM, TANK_IN, TANK_LOW, TANK_HIGH, TANK_FLOOR, WH_HEAT, WH_DRAW, Z_SHARE, VW_FROM, VW_TO, V_TRIP,
       TRIP_HOLD, RETURN_WAIT, VQ_LOW, VQ_DEAD_LOW, VQ_DEAD_HIGH, VQ_HIGH, Q_MOST, PANEL_W, KETTLE_W, KETTLE_CHANCE, HP_Q,
       LOAD_Q, WINDOW, TO_MASS, CHARGE, R_BACK, X_BACK, R_LATERAL, X_LATERAL, R_LAST, X_LAST, SOURCE, LAG };
const i64 MARK = 0x504c55475331LL;
const i64 HALF = 1LL << 31;
enum { LATERALS = 16, DEPTH = 8, HOMES = 8, N = LATERALS * DEPTH, COUNT = N * HOMES };

__constant__ i64 c[C];

__host__ __device__ inline u64 mix(u64 key) {
  u64 z = key + 0x9e3779b97f4a7c15ULL;
  z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
  z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
  return z ^ (z >> 31);
}
__host__ __device__ inline u64 fold(u64 h, i64 w) { return (h ^ (u64)w) * 0x100000001b3ULL; }
const u64 FOLD_START = 0xcbf29ce484222325ULL;
__device__ inline i64 least(i64 a, i64 b) { return a < b ? a : b; }

// `home.rs`, line for line.
__device__ void home(const i64 *m, const i64 *p, i64 *s, i64 t, i64 v, i64 &watts, i64 &vars_out) {
  if (t % 60 == 0) {
    i64 r = (i64)mix((u64)p[KEY] + (u64)(t / 60) * 0x9e3779b9ULL) & 0x3fffffff;
    i64 mean = (m[LOAD] * p[LOAD_SCALE]) >> 10;
    s[DRAWN] = (mean * (512 + (r & 1023))) >> 10;
    if (((r >> 10) & 1023) < c[KETTLE_CHANCE]) s[DRAWN] += c[KETTLE_W];
    s[TAP] = ((r >> 20) & 1023) < m[HOT] ? 1 : 0;
  }
  i64 square = (v * v) >> 20;
  i64 base = (s[DRAWN] * (((1024 - c[Z_SHARE]) << 20) + c[Z_SHARE] * square)) >> 30;

  if (s[HP_LEFT] > 0) s[HP_LEFT] -= 1;
  else if (s[HP_ON] == 0 && s[AIR] < p[SET] - c[BAND]) { s[HP_ON] = 1; s[HP_LEFT] = c[HP_WAIT]; }
  else if (s[HP_ON] == 1 && s[AIR] > p[SET] + c[BAND]) { s[HP_ON] = 0; s[HP_LEFT] = c[HP_WAIT]; }
  i64 heat = (s[HP_ON] * m[HP_HEAT] * p[HP_SIZE]) >> 10;
  i64 pump = (s[HP_ON] * m[HP_DRAW] * p[HP_SIZE]) >> 10;

  i64 low = m[PEAK] == 1 ? c[TANK_FLOOR] : c[TANK_LOW];
  if (s[TANK] < low) s[WH_ON] = 1;
  else if (s[TANK] > c[TANK_HIGH]) s[WH_ON] = 0;
  bool crowded = base + pump + c[WH_DRAW] > c[PANEL_W];
  i64 wh = crowded ? 0 : s[WH_ON];

  if (s[AWAY] > 0) {
    s[AWAY] -= 1; s[OVER] = 0; s[WATTS] = 0; s[VARS] = 0;
  } else {
    i64 sun = (p[PV_W] * m[SUN]) >> 10;
    if (v > c[VW_FROM]) {
      i64 room = v < c[VW_TO] ? c[VW_TO] - v : 0;
      sun = sun * room / (c[VW_TO] - c[VW_FROM]);
    }
    i64 most = (p[PV_W] * c[Q_MOST]) >> 10;
    i64 vars = 0;
    if (v > c[VQ_DEAD_HIGH]) vars = most * (least(v, c[VQ_HIGH]) - c[VQ_DEAD_HIGH]) / (c[VQ_HIGH] - c[VQ_DEAD_HIGH]);
    else if (v < c[VQ_DEAD_LOW]) {
      i64 down = v > c[VQ_LOW] ? v : c[VQ_LOW];
      vars = -(most * (c[VQ_DEAD_LOW] - down) / (c[VQ_DEAD_LOW] - c[VQ_LOW]));
    }
    s[WATTS] += (((sun << 10) - s[WATTS]) * c[LAG]) >> 10;
    s[VARS] += (((vars << 10) - s[VARS]) * c[LAG]) >> 10;
    if (v > c[V_TRIP]) {
      s[OVER] += 1;
      if (s[OVER] >= c[TRIP_HOLD]) { s[AWAY] = c[RETURN_WAIT]; s[OVER] = 0; s[TRIPS] += 1; }
    } else s[OVER] = 0;
  }
  i64 sun = s[WATTS] >> 10, vars = s[VARS] >> 10;

  i64 net = base + pump + wh * c[WH_DRAW] - sun;
  for (int b = 0; b < 2; b++) {
    i64 &level = s[b == 0 ? SOC : PLUG];
    i64 most_j = p[b == 0 ? BAT_J : PLUG_J], most_w = p[b == 0 ? BAT_W : PLUG_W];
    if (net < 0 && !crowded) {
      i64 charge = least(least(-net, most_w), most_j - level);
      level += (charge * c[CHARGE]) >> 10;
      net += charge;
    } else if (net > 0 && m[PEAK] == 1) {
      i64 given = least(least(net, most_w), level);
      level -= given;
      net -= given;
    }
  }

  i64 to_mass = (base * c[TO_MASS]) >> 10;
  i64 qa = heat + base - to_mass - wh * (c[WH_HEAT] - c[WH_DRAW]);
  i64 qm = to_mass + ((m[SUN] * c[WINDOW]) >> 10);
  i64 air = s[AIR], mass = s[MASS], tank = s[TANK];
  s[AIR] = air + ((c[AIR_OUT] * (m[TO] - air) + c[AIR_MASS] * (mass - air) + c[AIR_QA] * qa + c[AIR_QM] * qm + HALF) >> 32);
  s[MASS] = mass + ((c[MASS_OUT] * (m[TO] - mass) + c[MASS_AIR] * (air - mass) + c[MASS_QA] * qa + c[MASS_QM] * qm + HALF) >> 32);
  s[TANK] = tank + ((c[TANK_LOSS] * (c[TANK_ROOM] - tank) + c[TANK_GAIN] * (wh * c[WH_HEAT]) + s[TAP] * c[TANK_DRAW] * (c[TANK_IN] - tank) + HALF) >> 32);
  s[JOULES] += net;
  watts = net;
  vars_out = ((pump * c[HP_Q]) >> 10) + ((base * c[LOAD_Q]) >> 10) + vars;
}

// One feeder to a block. `matrix` picks the way to the voltages.
__global__ void run(const i64 *minutes, const i64 *own, i64 *state, i64 *volts, u64 *hash, i64 from, int seconds, bool matrix) {
  __shared__ i64 p[N], q[N], v[N], lp[LATERALS], lq[LATERALS];
  const int f = blockIdx.x, i = threadIdx.x, k = i / HOMES;
  i64 s[S], o[P];
  for (int j = 0; j < S; j++) s[j] = state[((size_t)f * COUNT + i) * S + j];
  for (int j = 0; j < P; j++) o[j] = own[((size_t)f * COUNT + i) * P + j];
  u64 h = 0;
  if (i < N) { v[i] = volts[f * N + i]; h = hash[f * N + i]; p[i] = 0; q[i] = 0; }
  if (i < LATERALS) { lp[i] = 0; lq[i] = 0; }
  __syncthreads();
  i64 row[M];
  for (int e = 0; e < seconds; e++) {
    i64 t = from + e;
    if (e == 0 || t % 60 == 0) for (int j = 0; j < M; j++) row[j] = minutes[(t / 60) % MINUTES * M + j];
    i64 dp, dq;
    home(row, o, s, t, v[k], dp, dq);
    atomicAdd((u64 *)&p[k], (u64)dp);
    atomicAdd((u64 *)&q[k], (u64)dq);
    __syncthreads();
    if (matrix) {
      if (i < N) {
        i64 drop = 0;
        const int kl = i / DEPTH, kd = i % DEPTH;
        for (int j = 0; j < N; j++) {
          const int jl = j / DEPTH, jd = j % DEPTH;
          i64 back = min(kl, jl) + 1, along = kl == jl ? min(kd, jd) + 1 : 0, own1 = i == j;
          drop += (c[R_BACK] * back + c[R_LATERAL] * along + c[R_LAST] * own1) * p[j] +
                  (c[X_BACK] * back + c[X_LATERAL] * along + c[X_LAST] * own1) * q[j];
        }
        h = fold(h, (c[SOURCE] - drop) >> 24);
        dp = (c[SOURCE] - drop) >> 24;
      }
      __syncthreads();
      if (i < N) { v[i] = dp; p[i] = 0; q[i] = 0; }
      __syncthreads();
    } else {
      if (i < LATERALS) {
        i64 a = 0, b = 0;
        for (int d = 0; d < DEPTH; d++) { a += p[i * DEPTH + d]; b += q[i * DEPTH + d]; }
        lp[i] = a; lq[i] = b;
      }
      __syncthreads();
      if (i < LATERALS) {
        i64 head = c[SOURCE];
        for (int j = 0; j < LATERALS; j++) head -= (min(i, j) + 1) * (c[R_BACK] * lp[j] + c[X_BACK] * lq[j]);
        i64 a = lp[i], b = lq[i];
        for (int d = 0; d < DEPTH; d++) {
          const int x = i * DEPTH + d;
          head -= c[R_LATERAL] * a + c[X_LATERAL] * b;
          v[x] = (head - c[R_LAST] * p[x] - c[X_LAST] * q[x]) >> 24;
          a -= p[x]; b -= q[x];
          p[x] = 0; q[x] = 0;
        }
      }
      __syncthreads();
      if (i < N) h = fold(h, v[i]);
    }
  }
  for (int j = 0; j < S; j++) state[((size_t)f * COUNT + i) * S + j] = s[j];
  if (i < N) { volts[f * N + i] = v[i]; hash[f * N + i] = h; }
}

// `float.rs`, line for line, with the sums in the same order: a transformer's homes one after another.
__global__ void run_float(const i64 *minutes, const i64 *own, double *state, double *volts, u64 *hash, i64 from, int seconds) {
  __shared__ double each_p[COUNT], each_q[COUNT], p[N], q[N], v[N], fp[LATERALS], fq[LATERALS], lp[LATERALS], lq[LATERALS];
  const int f = blockIdx.x, i = threadIdx.x, k = i / HOMES;
  const double unit = 1.0 / 4294967296.0, degree = 1.0 / 16777216.0, down = 1.0 / (16777216.0 * 1048576.0);
  const double ao = c[AIR_OUT] * unit, am = c[AIR_MASS] * unit, aq = c[AIR_QA] * unit / 16777216.0;
  const double mo = c[MASS_OUT] * unit, ma = c[MASS_AIR] * unit, z = c[Z_SHARE] / 1024.0;
  const double rb = c[R_BACK] * down, xb = c[X_BACK] * down, rl = c[R_LATERAL] * down, xl = c[X_LATERAL] * down;
  const double rt = c[R_LAST] * down, xt = c[X_LAST] * down;
  double s[5];
  for (int j = 0; j < 5; j++) s[j] = state[((size_t)f * COUNT + i) * 5 + j];
  const i64 *o = &own[((size_t)f * COUNT + i) * P];
  const double set = o[SET] * degree, size = o[HP_SIZE] / 1024.0, scale = (double)o[LOAD_SCALE], pv = (double)o[PV_W];
  u64 h = 0;
  if (i < N) { v[i] = volts[f * N + i]; h = hash[f * N + i]; }
  __syncthreads();
  for (int e = 0; e < seconds; e++) {
    const i64 *m = &minutes[((from + e) / 60) % MINUTES * M];
    if (s[3] > 0.0) s[3] -= 1.0;
    else if (s[2] == 0.0 && s[0] < set - 0.5) { s[2] = 1.0; s[3] = (double)c[HP_WAIT]; }
    else if (s[2] == 1.0 && s[0] > set + 0.5) { s[2] = 0.0; s[3] = (double)c[HP_WAIT]; }
    const double out = m[TO] * degree;
    const double mean = (double)m[LOAD] * scale / 1024.0;
    const double base = mean * ((1.0 - z) + z * v[k] * v[k]);
    const double pump = s[2] * (double)m[HP_DRAW] * size;
    const double heat = s[2] * (double)m[HP_HEAT] * size + base;
    const double sun = pv * (double)m[SUN] / 1024.0;
    const double air = s[0], mass = s[1];
    s[0] = air + ao * (out - air) + am * (mass - air) + aq * heat;
    s[1] = mass + mo * (out - mass) + ma * (air - mass);
    const double net = base + pump - sun;
    s[4] += net;
    each_p[i] = net; each_q[i] = pump * 0.2;
    __syncthreads();
    if (i < N) {
      double a = 0.0, b = 0.0;
      for (int j = 0; j < HOMES; j++) { a += each_p[i * HOMES + j]; b += each_q[i * HOMES + j]; }
      p[i] = a; q[i] = b;
    }
    __syncthreads();
    if (i < LATERALS) {
      double a = 0.0, b = 0.0;
      for (int d = 0; d < DEPTH; d++) { a += p[i * DEPTH + d]; b += q[i * DEPTH + d]; }
      lp[i] = a; lq[i] = b;
    }
    __syncthreads();
    if (i == 0) {
      double a = 0.0, b = 0.0;
      for (int l = LATERALS - 1; l >= 0; l--) {
        if (l == LATERALS - 1) { a = lp[l]; b = lq[l]; } else { a = lp[l] + a; b = lq[l] + b; }
        fp[l] = a; fq[l] = b;
      }
      double head = 1.0;
      for (int l = 0; l < LATERALS; l++) { head -= rb * fp[l] + xb * fq[l]; lp[l] = head; }
    }
    __syncthreads();
    if (i < LATERALS) {
      double tp = 0.0, tq = 0.0, drops[DEPTH];
      for (int d = DEPTH - 1; d >= 0; d--) { tp += p[i * DEPTH + d]; tq += q[i * DEPTH + d]; drops[d] = rl * tp + xl * tq; }
      double at = lp[i];
      for (int d = 0; d < DEPTH; d++) { at -= drops[d]; v[i * DEPTH + d] = at - rt * p[i * DEPTH + d] - xt * q[i * DEPTH + d]; }
    }
    __syncthreads();
    if (i < N) { double x = v[i]; h = fold(h, *(i64 *)&x); }
  }
  for (int j = 0; j < 5; j++) state[((size_t)f * COUNT + i) * 5 + j] = s[j];
  if (i < N) { volts[f * N + i] = v[i]; hash[f * N + i] = h; }
}

static void must(cudaError_t e, const char *what) {
  if (e != cudaSuccess) { fprintf(stderr, "feeder: %s: %s\n", what, cudaGetErrorString(e)); exit(1); }
}

template <class T> static T *up(const std::vector<T> &a) {
  T *d;
  must(cudaMalloc(&d, a.size() * sizeof(T)), "room on the GPU");
  must(cudaMemcpy(d, a.data(), a.size() * sizeof(T), cudaMemcpyHostToDevice), "copy to the GPU");
  return d;
}

int main(int argc, char **argv) {
  if (argc < 4) { fprintf(stderr, "feeder CASE SECONDS FEEDERS [matrix|float]\n"); return 2; }
  const int seconds = atoi(argv[2]), feeders = atoi(argv[3]);
  const bool matrix = argc > 4 && !strcmp(argv[4], "matrix"), real = argc > 4 && !strcmp(argv[4], "float");
  FILE *in = fopen(argv[1], "rb");
  if (!in) { fprintf(stderr, "feeder: cannot read %s\n", argv[1]); return 2; }
  std::vector<i64> row;
  i64 word;
  while (fread(&word, 8, 1, in) == 1) row.push_back(word);
  fclose(in);
  if (row.size() < FRONT || row[0] != MARK || row[1] != LATERALS || row[2] != DEPTH || row[3] != HOMES || row[4] < feeders) {
    fprintf(stderr, "feeder: the case is not of this shape, or has too few feeders\n");
    return 2;
  }
  const size_t all = row[4] * COUNT, tables = FRONT + C, owns = tables + MINUTES * M, starts = owns + all * P;
  if (row.size() != starts + all * S) { fprintf(stderr, "feeder: the case has the wrong length\n"); return 2; }
  must(cudaMemcpyToSymbol(c, &row[FRONT], C * sizeof(i64)), "the shared figures");
  std::vector<i64> minutes(row.begin() + tables, row.begin() + owns), own(row.begin() + owns, row.begin() + owns + (size_t)feeders * COUNT * P);
  std::vector<i64> state(row.begin() + starts, row.begin() + starts + (size_t)feeders * COUNT * S);
  std::vector<i64> volts((size_t)feeders * N, row[FRONT + SOURCE] >> 24);
  std::vector<u64> hash((size_t)feeders * N, FOLD_START);
  std::vector<double> fstate((size_t)feeders * COUNT * 5, 0.0), fvolts((size_t)feeders * N, 1.0);
  for (size_t h = 0; h < (size_t)feeders * COUNT; h++) {
    fstate[h * 5] = state[h * S + AIR] / 16777216.0;
    fstate[h * 5 + 1] = state[h * S + MASS] / 16777216.0;
  }
  i64 *dm = up(minutes), *dow = up(own), *ds = up(state), *dv = up(volts);
  u64 *dh = up(hash);
  double *dfs = up(fstate), *dfv = up(fvolts);
  auto began = std::chrono::steady_clock::now();
  // The driver stops a kernel that runs for long on a GPU with a screen, so a run goes over in pieces of ten minutes.
  for (int from = 0; from < seconds; from += 600) {
    const int e = seconds - from < 600 ? seconds - from : 600;
    if (real) run_float<<<feeders, COUNT>>>(dm, dow, dfs, dfv, dh, from, e);
    else run<<<feeders, COUNT>>>(dm, dow, ds, dv, dh, from, e, matrix);
    must(cudaGetLastError(), "the launch");
    must(cudaDeviceSynchronize(), "the run");
  }
  const double ms = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - began).count();
  must(cudaMemcpy(state.data(), ds, state.size() * 8, cudaMemcpyDeviceToHost), "copy back");
  must(cudaMemcpy(fstate.data(), dfs, fstate.size() * 8, cudaMemcpyDeviceToHost), "copy back");
  must(cudaMemcpy(hash.data(), dh, hash.size() * 8, cudaMemcpyDeviceToHost), "copy back");
  u64 over = FOLD_START;
  for (int f = 0; f < feeders; f++) {
    u64 d = FOLD_START;
    if (!real) {
      for (int k = 0; k < N; k++) {
        d = fold(d, (i64)hash[f * N + k]);
        for (int j = 0; j < HOMES * S; j++) d = fold(d, state[(((size_t)f * N + k) * HOMES) * S + j]);
      }
    } else {
      for (int k = 0; k < N; k++) d = fold(d, (i64)hash[f * N + k]);
    }
    over = fold(over, (i64)d);
    printf("feeder %d %016llx\n", f, d);
  }
  printf("gpu %s seconds %d ms %.0f digest %016llx feeders %d\n", real ? "float" : matrix ? "matrix" : "tree", seconds, ms, over, feeders);
  return 0;
}
