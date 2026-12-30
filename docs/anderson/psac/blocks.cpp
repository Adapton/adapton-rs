// Single-worker PSAC++ implementation of the anderson_blocks reduction.
#include <algorithm>
#include <chrono>
#include <cstdint>
#include <iostream>
#include <fstream>
#include <iterator>
#include <string>
#include <utility>
#include <vector>
#include <psac/psac.hpp>

#ifdef FIRST_USE
#include <sys/resource.h>
static long faults() {
  rusage r{};
  if(getrusage(RUSAGE_SELF,&r)!=0) std::abort();
  return r.ru_minflt;
}
#endif

// Both fields are residues modulo 2^30. Keep the arithmetic wide in both builds.
#ifdef INLINE_SUMMARY
using Answer = std::pair<uint32_t,uint32_t>;
static_assert(sizeof(Answer)==8);
// Check the complete wrapper against the pinned library's inline storage.
// Its debug layout can exceed the slot even when the payload fits.
static_assert(sizeof(psac::AnyModInline<Answer>)<=sizeof(psac::AnyMod::storage));
static_assert(alignof(psac::AnyModInline<Answer>)<=alignof(psac::AnyMod));
#else
using Answer = std::pair<uint64_t,uint64_t>;
static_assert(sizeof(Answer)==16);
#endif
using Block = psac::Mod<std::string>;
constexpr uint64_t mask = (1ULL << 30) - 1;

#ifdef CHECK_WORK
static size_t leaf_count=0, join_count=0;
#endif

Answer reduce_block(const std::string& bytes, int limit) {
#ifdef CHECK_WORK
  ++leaf_count;
#endif
  uint64_t h=0, p=1;
  for (unsigned char v : bytes) {
    if (v < limit) {
      h = (257*h+v)&mask;
      p = (257*p)&mask;
    }
  }
  return {h,p};
}

Answer combine(Answer x, Answer y) {
#ifdef CHECK_WORK
  ++join_count;
#endif
  return {(uint64_t(x.first)*y.second+y.first)&mask, (uint64_t(x.second)*y.second)&mask};
}

psac_function(tree, Block* a, size_t n, int limit, psac::Mod<Answer>* out) {
  if (n == 1) {
    psac_read((const std::string& bytes), (a), {
      psac_write(out, reduce_block(bytes,limit));
    });
  } else {
    auto* left = psac_alloc(Answer);
    auto* right = psac_alloc(Answer);
    psac_par(
      psac_call(tree,a,n/2,limit,left),
      psac_call(tree,a+n/2,n-n/2,limit,right)
    );
    psac_read((auto x,auto y),(left,right),{
      psac_write(out,combine(x,y));
    });
  }
}

int main(int argc,char** argv) {
  if (argc < 6 || parlay::num_workers()!=1) {
    std::cerr << "Use PARLAY_NUM_THREADS=1 and pass --batch mode kind width size [index byte ...]\n";
    return 2;
  }
  std::string mode(argv[2]);
  int limit=std::stoi(argv[3])==0 ? 255 : 125;
  size_t width=std::stoul(argv[4]), batch=std::stoul(argv[5]);
  std::string data((std::istreambuf_iterator<char>(std::cin)),{});
  if (data.empty() || !width || data.size()%width || !batch || (argc-6)%(2*batch)) return 2;
  std::vector<std::pair<size_t,unsigned char>> edits;
  for(int i=6;i<argc;i+=2) {
    auto pos=std::stoul(argv[i]), v=std::stoul(argv[i+1]);
    if(pos>=data.size() || v>255) return 2;
    edits.emplace_back(pos,v);
  }
  // Check Linux process thread count in addition to scheduler configuration.
  auto check_threads=[] {
    std::ifstream status("/proc/self/status");
    std::string field;
    while (status >> field) {
      if (field=="Threads:") { int n=0; status>>n; return n==1; }
      std::getline(status,field);
    }
    return false;
  };
  if (!check_threads()) return 3;
  bool probe=mode.find("prime-")==0;
  using Clock=std::chrono::steady_clock;
  auto ns=[](auto t){return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-t).count();};
  int64_t pre=0, setup=0, build=0, read=0;
#ifdef FIRST_USE
  long before=faults();
#endif
  if(probe) {
    auto t=Clock::now();
    if(mode=="prime-tiny") {
      Block a[2];
      psac_write(&a[0],std::string("a"));
      psac_write(&a[1],std::string("b"));
      psac::Mod<Answer> out;
      auto tiny=psac_run(tree,a,2,limit,&out);
      if(out.value!=reduce_block("ab",limit)) return 4;
    } else if(mode=="prime-pool") {
      parlay::type_allocator<psac::SNode>::free(parlay::type_allocator<psac::SNode>::alloc());
      parlay::type_allocator<psac::PNode>::free(parlay::type_allocator<psac::PNode>::alloc());
#ifdef FIRST_USE
    } else if(mode=="prime-default") {
      (void)parlay::internal::get_default_allocator();
    } else if(mode=="prime-mod") {
      psac::AnyMod m{psac::type_tag<Answer>{}};
      if(m.is_inline<Answer>() != (sizeof(Answer)<=8)) return 5;
    } else if(mode=="prime-leaf") {
      Block input;
      psac_write(&input,std::string("a"));
      psac::Mod<Answer> out;
      auto leaf=psac_run(tree,&input,1,limit,&out);
      if(out.value!=reduce_block("a",limit)) return 4;
#endif
    } else if(mode!="prime-cold" && mode!="prime-fresh") return 2;
    if(mode!="prime-cold" && mode!="prime-fresh") pre=ns(t);
    mode=mode=="prime-fresh" ? "fresh" : "adapter";
  }
#ifdef FIRST_USE
  long primed=faults(), built=primed;
#endif
  const std::string initial=data;
  for (int run=0;run<(probe?1:2);run++) {
    data=initial;
    using Clock=std::chrono::steady_clock;
    auto start=Clock::now();
    std::vector<Answer> answers;
    std::vector<int64_t> times, cleanup;
    auto sample=[&](Answer a){
      auto ns=std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-start).count();
#ifdef CHECK_WORK
      std::cerr << leaf_count << "," << join_count << "\n";
      leaf_count=join_count=0;
#endif
      times.push_back(ns);
      cleanup.push_back(0);
      answers.push_back(a);
    };
    if(mode=="fresh") {
      sample(reduce_block(data,limit));
      for(size_t i=0;i<edits.size();i+=batch) {
        start=Clock::now();
        for(size_t j=i;j<i+batch;j++) data[edits[j].first]=edits[j].second;
        sample(reduce_block(data,limit));
      }
    } else if(mode=="buffered" || mode=="adapter" || mode=="direct") {
      const bool buffered=mode!="direct";
      const bool api=mode=="adapter";
      size_t count=data.size()/width;
      std::string copy;
      if(api) copy=data;
      auto& editor=api ? copy : data;
      std::vector<Block> blocks(count);
      std::vector<bool> seen(buffered ? count : 0);
      std::vector<size_t> touched;
      for(size_t j=0;j<count;j++) psac_write(&blocks[j],editor.substr(j*width,width));
      psac::Mod<Answer> root;
      if(probe) setup=ns(start);
      auto computation=psac_run(tree,blocks.data(),count,limit,&root);
      if(probe) build=ns(start)-setup;
      sample(root.value);
      if(probe) read=times[0]-setup-build;
#ifdef FIRST_USE
      built=faults();
#endif
      for(size_t i=0;i<edits.size();i+=batch) {
        start=Clock::now();
        if(api) {
          for(size_t j=i;j<i+batch;j++) if(edits[j].first>=editor.size()) return 2;
        }
        for(size_t j=i;j<i+batch;j++) {
          auto [pos,v]=edits[j];
          editor[pos]=v;
          size_t block=pos/width;
          if(!buffered) {
            psac_write(&blocks[block],editor.substr(block*width,width));
          } else if(!seen[block]) {
            seen[block]=true;
            touched.push_back(block);
          }
        }
        for(size_t block:touched) {
          psac_write(&blocks[block],editor.substr(block*width,width));
          seen[block]=false;
        }
        touched.clear();
        psac_propagate(computation);
        sample(root.value);
        auto gc=Clock::now();
        psac::GarbageCollector::run();
        cleanup.back()=std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now()-gc).count();
      }
    } else return 2;
    for(size_t i=0;i<times.size();i++) {
      std::cout<<times[i]<<","<<answers[i].first<<","<<cleanup[i];
      if(probe) std::cout<<","<<pre<<","<<setup<<","<<build<<","<<read;
#ifdef FIRST_USE
      std::cout<<","<<answers[i].second<<","<<primed-before<<","<<built-primed;
#endif
      std::cout<<"\n";
    }
    if (!check_threads()) return 3;
  }
}
