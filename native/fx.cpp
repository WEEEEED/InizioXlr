// غلاف بسيط لمكتبة Signalsmith Stretch (MIT) عشان نناديها من Rust
#include "signalsmith-stretch/signalsmith-stretch.h"

using Stretch = signalsmith::stretch::SignalsmithStretch<float>;

extern "C" {

void *wx_ps_new(int block, int interval) {
	auto *s = new Stretch();
	s->configure(1, block, interval);
	return s;
}

void wx_ps_free(void *p) {
	delete static_cast<Stretch *>(p);
}

void wx_ps_reset(void *p) {
	static_cast<Stretch *>(p)->reset();
}

// semis: طبقة الصوت، formant: الحنجرة (بعد تعويض الطبقة)، base: تردد الصوت التقريبي (0 = تلقائي)
void wx_ps_set(void *p, float semis, float formant, float base, float sampleRate) {
	auto *s = static_cast<Stretch *>(p);
	s->setTransposeSemitones(semis, 8000.0f / sampleRate);
	s->setFormantSemitones(formant, true);
	s->setFormantBase(base > 0 ? base / sampleRate : 0);
}

void wx_ps_process(void *p, const float *in, float *out, int n) {
	auto *s = static_cast<Stretch *>(p);
	const float *ins[1] = {in};
	float *outs[1] = {out};
	s->process(ins, n, outs, n);
}

int wx_ps_latency(void *p) {
	auto *s = static_cast<Stretch *>(p);
	return s->inputLatency() + s->outputLatency();
}

}
