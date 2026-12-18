# MeMo: memory as a model

Status: paused, nothing decided. Paper: arXiv 2605.15156.

## The idea
A small model is fine-tuned on question and answer pairs written from a set of documents. A larger frozen model answers by questioning it in three stages: ground the question, identify the subject, seek the answer. Only the small model is trained.

## What we know
- The likely official code is `github.com/arunv3rma/MeMo`. It links a Hugging Face collection that has not been opened. Downloaded memories would not know this project.
- A third-party reproduction (`github.com/sourav-dhar/MEMo`, 41 questions) reports 22% for its 1.5B memory with the full protocol and 83% for BM25 search.

## Prototype so far
In `Work/memo-proto`, outside the repository: data made from this repository's docs (1,879 training pairs, 30 held-out questions), and scripts for training, the protocol, BM25, a memory-free baseline and grading. No model has been trained: the first run ran out of GPU memory and the second was stopped. No evaluation has been run.

## Options
1. Train `Qwen2.5-0.5B-Instruct` on our docs and compare against BM25. A fair test; BM25 is expected to win.
2. Try released weights on the paper's benchmarks, if one is small enough for 8 GB.
3. Drop MeMo and improve search over Vivianne's memory.

## Success bar
Ship nothing unless the memory beats BM25 on held-out questions about our own documents.
