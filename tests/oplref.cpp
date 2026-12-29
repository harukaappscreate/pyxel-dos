// Reference for tests: ymfm (BSD-3-Clause, Aaron Giles). usage: ymref <in> <out>   in: u32 total samples (49716 Hz), u32 events, then u32 sample, u8 reg, u8 value, 2 empty
#include <cstdio>
#include <vector>
#include <cstdint>
#include <cstring>
#include "ymfm_opl.h"
struct I : ymfm::ymfm_interface {};
int main(int c, char** v) { FILE* f = fopen(v[1], "rb"); std::vector<uint8_t> d; uint8_t b[65536]; size_t n; while ((n = fread(b, 1, sizeof b, f)) > 0) d.insert(d.end(), b, b + n); fclose(f); uint32_t total, ev; memcpy(&total, &d[0], 4); memcpy(&ev, &d[4], 4); I i; ymfm::ym3812 y(i); y.reset(); uint32_t k = 0; f = fopen(v[2], "wb"); std::vector<int16_t> o;
  for (uint32_t s = 0; s < total; s++) { while (k < ev) { uint32_t at; memcpy(&at, &d[8 + 8 * k], 4); if (at > s) break; y.write_address(d[12 + 8 * k]); y.write_data(d[13 + 8 * k]); k++; } ymfm::ym3812::output_data x; y.generate(&x); int m = x.data[0]; o.push_back(m < -32768 ? -32768 : m > 32767 ? 32767 : m); } fwrite(o.data(), 2, o.size(), f); fclose(f); }
