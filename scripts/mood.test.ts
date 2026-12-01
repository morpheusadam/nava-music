// Run: node scripts/mood.test.ts   (Node 22.6+ strips the types itself)
import assert from 'node:assert/strict';
import { keywordScores, lyricsScores, audioScores, blend, top, MoodGate, BeatTracker } from '../src/lib/mood.ts';

assert.equal(top(keywordScores('Ebi - Delam Tange (غمگین)')), 'sad');
assert.equal(top(keywordScores('آهنگ عاشقانه جدید')), 'romantic');
assert.equal(top(keywordScores('lofi beats to study / relax')), 'calm');
assert.equal(top(keywordScores('Club Remix (BASS BOOSTED)')), 'energetic');
assert.equal(top(keywordScores('Slipknot - Duality (metal)')), 'angry');

assert.equal(top(lyricsScores('I cry alone, tears in the rain, you are gone, goodbye, I am lost')), 'sad');
assert.deepEqual(Object.values(lyricsScores('la la la')).every((v) => v === 0), true, 'too little evidence = zero');

assert.equal(top(audioScores({ energy: 0.9, bright: 0.7, bpm: 140, bassy: 0.4 })), 'energetic');
assert.equal(top(audioScores({ energy: 0.1, bright: 0.5, bpm: 70, bassy: 0.3 })), 'calm');
assert.equal(top(audioScores({ energy: 0.15, bright: 0.1, bpm: 70, bassy: 0.3 })), 'sad');

// Keywords tip a neutral audio picture.
const neutral = audioScores({ energy: 0.4, bright: 0.45, bpm: 100, bassy: 0.3 });
assert.equal(top(blend(neutral, keywordScores('love song عاشقانه'), null)), 'romantic');

// Hysteresis: one noisy update does not flip the mood.
const g = new MoodGate(0.08, 3);
g.force('calm');
const happy = { ...keywordScores(''), happy: 0.9 };
assert.equal(g.update(happy), 'calm');
assert.equal(g.update(keywordScores('')), 'calm');
assert.equal(g.update(happy), 'calm');
assert.equal(g.update(happy), 'calm');
assert.equal(g.update(happy), 'happy');

// Beat tracker finds ~120 bpm from a 500 ms pulse sampled at 10 Hz.
const b = new BeatTracker();
for (let t = 0; t < 12000; t += 100) b.push(t % 500 === 0 ? 0.8 : 0.2, t);
assert.ok(Math.abs(b.bpm - 120) <= 4, `bpm ${b.bpm}`);
console.log('mood tests: all passed');
