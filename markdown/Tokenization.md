---
id: "tokenization"
title: "Tokenization: How LLMs Actually Read Human Language"
date: "Mar 05, 2026"
tags: ["Tokenization", "LLM", "Generative-AI", "Machine-Learning"]

---
## Introduction

As Large Language Models (LLMs) have been developed and researched more thoroughly, their ability to write text has gotten exponentially better. The best models output text that is virtually indistinguishable from human writing.

While writing my own [Inference Engine](https://github.com/D-Vspec/inferenceEngine) from scratch, I quickly realized that the bridge between raw text and mathematical vectors is far from intuitive.  I hit my first major roadblock trying to write a decent tokenizer.  Contrary to popular belief, each word is not necessarily a token. This blog post is a look into all my learnings from this project, both about the algorithms used and what data structures were most appropriate.

## Setting the stage

Tokenization is the process of taking input text, and breaking it into smaller, predefined units called tokens.  A major challenge of any natural processing model is representing language mathematics. You can't really do any math operations on english words after all.  
Each token is mapped to an ID and corresponding high dimensional embedding vector (think upwards of 4096 dimensions), on which the transformer can perform mathematical operations.

The general understanding of an LLM, is that each word is broken into a token. This however, is very impractical.  There are around a million total words in the English language _alone_ . If we are to assume each dimension is represented as a 16 bit float (F16), some quick calculations reveal the following 

$$4096 * 2 = 8192  Bytes$$

This shows that each word takes up 8 KiloBytes of space. 
Scaling this to all english words, 

$$
8 Kb * 1,000,000 = 8 Gb
$$
The vocabulary of english alone would take up 8 Gigabytes of RAM. This is not accounting for the fact that LLMs support a wide variety of languages, and all the weights and biases needed to be stored for the attention process. No consumer hardware could come close to running a model.
In addition, language is not static. New words keep getting created and used, and updating the vocabulary, not to mention the logistical nightmare of keeping track of and finding all the vocabulary being created on a daily basis. Formally, this is termed as the __Out-Of-Vocabulary__ (OOV) problem, where a model encounters words it has never seen before. Try using the word "skibidi" to GPT-3, and it reacts like an old man. It doesn't recognise your words, and strips away all its context and humour, hallucinating trying to find out what you really mean. 

 "Why not just encode each character?"

Sound approach, even used by Andrej Karpathy in [The Unreasonable Effectiveness of Recurrent Neural Networks](https://karpathy.github.io/2015/05/21/rnn-effectiveness/) . If you limit yourself to just ascii characters, you could even get away with  a vocabulary of  256 characters.  However, each sentence in english contains about 75 - 100 characters, including punctuation and whitespaces.  An LLM's context length (the amount of tokens an LLM can process at a time) is limited. This puts a hard limit on how long responses can be, and models will struggle to generate large paragraphs. In addition, a single character has no meaning on its own. Models would require multiple extra layers just to maintain semantic density. Ask it to generate a large essay, and by the end your model would output gibberish.  

## Byte Pair Encoding


![[Pasted image 20260305210655.png|697]]

BPE works by grouping together the most common letters together, replacing the most common pairs by a single, unused byte. Initially Byte Pair Encoding (BPE) was a simple text compression algorithm made in the 90s. It has now been adapted for NLP. 

The natural question that arises is how the model knows what the most common pairs are. In a standard GGUF file, the metadata of a model contain a key called tokenizer.ggml.merges.  If one were to print the rules in this array, it would look like this

```
Rule 0: 'Ġ t' 
Rule 1: 'e r' 
Rule 2: 'i n' 
Rule 3: 'Ġ a' 
Rule 4: 'o n' 
.
.
.
```

In this context, Ġ encodes the space character. The space in the file is a delimiter. 
The "o n" rule tells the model 
$$ o + n = on $$
### Implementation

#### My Jugaad

Initially, when prototyping my engine, I came up with this brute force approach

```cpp
        while (!tempToken.empty()) {
            bool found = false;
            for (size_t len = tempToken.size(); len >= 1; --len) {
                std::string prefix = tempToken.substr(0, len);
                if (vocab.find(prefix) != vocab.end()) {
                    std::cout << "  Matched: \"" << prefix << "\" -> " << vocab.at(prefix) << std::endl;
                    tokenIds.push_back(vocab.at(prefix));
                    tempToken = tempToken.substr(len);
                    found = true;
                    break;
                }
            }
            if (!found) {
                std::cerr << "Unknown token: " << tempToken[0] << std::endl;
                tempToken = tempToken.substr(1);
            }
        }
```

In essence, all I was doing was going char by char, checking if the string was a valid token.

This algorithm is spatial. It starts at the beginning of the string and "munches" the longest valid piece it can find in the vocabulary.
- **Step 1:** Look at "them". Is "them" in the vocab? No. Is "the"? No. Is "**th**"? **Yes**.
- **Action:** Consume "th". Remaining string: "em".
- **Step 2:** Look at "em". Is "em" in the vocab? No. Is "**e**"? **Yes**.
- **Action:** Consume "e". Remaining string: "m".
- **Step 3:** Look at "m". Is "**m**" in the vocab? **Yes**.
- **Action:** Consume "m".

**Resulting Tokens:** `[th]`, `[e]`, `[m]`

> **The Flaw:** Because it was greedy from left-to-right, it grabbed `th` immediately and never even considered that `he` might have been a more "important" or higher-priority merge. The most optimal tokenization scheme might have resulted in 2 tokens, but this is a good enough starting point. 

You end up with an $O(n^2)$ time complexity in the worst case but you usually end up with better performance than that.  I often find it beneficial to get a basic solution working, move to the next component,  and optimize only once all components work properly. If you intend to write your own engine, this is a perfectly fine starting off point, but it is far from optimal. Since the model expects optimal token merges, your final prediction quality will take a hit.

The other naive implementation of tokenization that comes to mind, is the iterative greedy approach.
The merges can be stored in a large hash map, like so 
```cpp
std::unordered_map<pair<std::string, std::string>, std::string>
```
(Note that cpp doesn't provide a hash function for pairs by default, you would have to write your own)

Then one can simply iterate through each character one by one.
Taking the string running, you would get

1. Is "r " a character   -> yes
2. Is "ru" a character -> yes
3. And so on, till the word is broken into `[run, n, ing]`

This approach might work for tokenization, but is incorrect for the actual BPE algorithm. BPE requires that merges be made according to priority. The optimal merge pattern might have been "ru" then "nn", but this approach fails to account for that.

In cpp, a priority queue can be used to store merge rules. 

```cpp
using MergeCandidate = std::pair<int, int>; // Each pair represents rank and position
std::priority_queue<MergeCandidate, std::vector<MergeCandidate>, std::greater<MergeCandidate>> MergeQueue;
```

We start by splitting the string into characters
`[ r, u, n, n, i, n, g ]`
Now, instead of blindly merging left-to-right, the tokenizer scans all adjacent pairs to find the one with the highest overall priority. (The index in which they appear in tokenizer.ggml.merges represents priority with 0 being the highest)

- Rank 10: `r `+ `u` → `ru`
- Rank 15: `n` + `n` → `nn`
- Rank 20: `ru` + `nn` → `runn`
- Rank 25: `i` + `n` → `in`
- Rank 30: `in` + `g` → `ing`

Pass 1: Available pairs: `(r,u)`, `(u,n)`, `(n,n)`, `(n,i)`, `(i,n)`, `(n,g)`
Highest priority is the one at rank 10.
Therefore your remaining characters are `[ ru, n, n, i, n, g ]`

This is repeated until the characters are `[runn, ing]`. Notice it uses fewer tokens than the naive run. Even though runn is a valid token, no merge rule exists for it, leading to it being treated as a separate token, wasting space. 
This requires multiple passes through the string, making it expensive. In addition, after each merge, the priority queue must be updated to remove the stale merges (merges using chars that are no longer a part of the array). Cpp's std::priority_queues dont allow for random deletion of their elements. Hence, the entire array must be scanned after every merge.  The final time  complexity hence comes to $O(n^2)$

That is extremely slow. If this was the algorithm used, it would take multiple minutes of time to simply process and tokenize large prompts. Combined with inference, you could have a conversation at a blazing 1 prompt per 10 minutes.  
To solve the stale deletion issue, instead of a standard priority queue, we implement the following

- **A Doubly Linked List:** Instead of a string or an array, the word is stored as a doubly linked list of characters. This means when we merge `i` and `n` into `in`, we don't have to shift the rest of the array. We simply update the left and right pointers in O(1) time.
- **The Priority Queue:** We scan the word exactly _once_ and push all adjacent pairs into a min-heap, sorted by their merge rank. Finding the highest-priority pair is now an O(1) operation.    
- **Lazy Deletion:** When a merge happens, the surrounding pairs become stale. Instead of executing an expensive O(N) search to delete them from the queue, we just set surrounding merges to stale using a flag. We leave the stale pairs in the heap.

```cpp
struct TokenNode { 
	std::string text; 
	TokenNode* prev; 
	TokenNode* next; 
	bool stale = false; // The key to lazy deletion
};
```

While accessing the top of the heap, if the node is stale, it is simply discarded. This negates the need for expensive $O(n)$ scans every deletion, and with the heapify step being $O(log(n))$, our complexity comes to $O(n  logn)$. 

## Why go through so much effort?

The most direct advantage of this system, is the vocabulary size. Using BPE, we no longer need to encode every word in the English language.  Instead, we can represent nearly any word, reducing our vocabulary size to 50,000. Doing the same math from before, this leads to a vocabulary size of around 400MB. Compared to our initial 8GB, that is nothing. 

This leaves us a lot of breathing room to include tokens in languages other than English. Current models, like Llama3 and GPT-5 can converse in multiple different languages. Their vocabulary and merge rules contain characters from a wide selection of languages. 

 This also helps us answer a separate question.

## Why are LLMs better at English than other languages?

LLMs are trained on public data scraped from the internet which is disproportionately full of English. By some estimates, over 50% of online content is in English, despite English being the native language of only ~5% of the world's population. 
### The Tokenization Disadvantage

Because BPE merge rules are derived from training data frequency, a model trained 
on mostly English text will have merge rules that are heavily optimized for English 
patterns. Common English subwords like `ing`, `tion`, `re`, `un` get their own 
tokens early in the merge priority list. 

For a language like Hindi, the tokenizer has far fewer high-priority merge rules. 
As a result, Hindi text gets broken down into much smaller, less meaningful 
fragments. Tokenizing the same semantic content in English and Hindi can result in 
Hindi using almost **double** the number of tokens.

This creates two concrete problems:

**1. Context Window Compression**

An LLM's context window is measured in tokens, not words or characters. If a Hindi 
prompt consumes twice as many tokens as an equivalent English prompt, you have half 
the effective context window left for the model's response. This is why LLMs tend 
to give noticeably shorter, less detailed responses in non-Latin languages — they're 
literally running out of room faster.

**2. Quadratic Attention Cost**

The attention mechanism at the heart of every transformer is quadratic in sequence 
length. This means if a Hindi sentence is twice as long in tokens as its 
English equivalent, it requires **4 times** the compute to process. At scale, across 
millions of queries, this is a significant infrastructure cost, and it means 
non-English users are getting a slower, more expensive, and less capable experience 
for the same underlying content.

### It Goes Beyond Tokenization

The tokenization disadvantage compounds with a training data disadvantage. Even 
setting tokens aside, the model has simply seen far fewer examples of Hindi grammar, 
idioms, and reasoning patterns. This means the attention weights and feed-forward 
layers are less calibrated for Hindi, hence the model has a weaker internal world model 
of how Hindi sentences are structured and what they mean.

### Is this being fixed?

Newer models are making deliberate efforts to address this. Meta's Llama 3 
significantly expanded its vocabulary from 32,000 tokens to 128,000 tokens, 
explicitly to improve tokenization efficiency across non-English languages. OpenAI's 
GPT-4o similarly improved multilingual token efficiency. The goal is to give 
non-English languages more "first class" merge rules, so that a Hindi sentence tokenizes into comparably sized chunks as an English one

