#include <algorithm>
#include <functional>
#include <chrono>
#include <cstdint>
#include <iostream>
#include <numeric>
#include <set>
#include <psac/examples/bst.hpp>

using Tree=Bst<int,int,uint64_t>;
using Node=NodePtr<int,int>;
using Keys=std::vector<std::pair<int,int>>;
uint64_t weight(int k){ return uint64_t(k)*k; }

// Benchmark extension, only for the inverse of an isolated leaf split.
void undo(Tree& tree,int k,int depth){
  auto* slot=&tree.root;
  while(depth--){
    auto* node=slot->value.get_inode();
    slot=k<node->key.value ? &node->left : &node->right;
  }
  auto* node=slot->value.get_inode();
  if(!node->left.value.is_leaf() || !node->right.value.is_leaf()) std::abort();
  auto keys=node->left.value.get_leaf()->arr.value;
  keys.emplace_back(node->key.value,node->val.value);
  auto& right=node->right.value.get_leaf()->arr.value;
  keys.insert(keys.end(),right.begin(),right.end());
  auto it=std::lower_bound(keys.begin(),keys.end(),std::make_pair(k,k));
  if(it==keys.end() || it->first!=k) std::abort();
  keys.erase(it);
  if(keys.size()!=tree.GRAN_LIMIT) std::abort();
  tree.write_lambda(slot,tree.make_tree(keys,0,keys.size()));
}

void ordered(Node p,Keys& keys){
  if(p.is_leaf()){
    auto& a=p.get_leaf()->arr.value;
    keys.insert(keys.end(),a.begin(),a.end());
  }else{
    auto* i=p.get_inode();
    ordered(i->left.value,keys);
    keys.emplace_back(i->key.value,i->val.value);
    ordered(i->right.value,keys);
  }
}
int main(int argc,char**argv){
  if(argc!=2 || parlay::num_workers()!=1) return 1;
  std::string mode=argv[1];
  int n,width,batch;
  std::cin>>n>>width>>batch;
  Keys keys;
  for(int i=1;i<=n;i++) keys.emplace_back(2*i,2*i);
  std::vector<Keys> changes(33);
  for(int i=1;i<=32;i++) for(int j=0,k;j<batch;j++){
    std::cin>>k;
    changes[i].emplace_back(k,k);
  }
  int depth=0;
  for(int size=n;size>width;size/=2) depth++;
  for(int run=0;run<2;run++){
    Tree tree(width);
    ReduceNode<uint64_t> result;
    psac::Computation comp;
    std::function<uint64_t(int)> map=weight;
    std::function<uint64_t(uint64_t,uint64_t)> add=std::plus<uint64_t>();
    std::set<int> set;
    std::vector<int> flat;
    uint64_t total=0;
    for(int step=0;step<=32;step++){
      auto t=std::chrono::steady_clock::now();
      if(mode=="psac"){
        if(!step){
          tree.batch_insert(keys);
          comp=psac_run(tree.mapreduce,tree.root.value,&result,uint64_t(0),map,add);
        }else{
          if(step<=16) tree.batch_insert(changes[step]);
          else for(auto [k,v]:changes[step]) undo(tree,k,depth);
          psac_propagate(comp);
        }
        total=result.val.value;
        psac::GarbageCollector::run();
      }else if(mode=="set"){
        if(!step) for(auto [k,v]:keys){ set.insert(set.end(),k); total+=weight(k); }
        for(auto [k,v]:changes[step]){
          if(step<=16){ if(!set.insert(k).second) std::abort(); total+=weight(k); }
          else { if(!set.erase(k)) std::abort(); total-=weight(k); }
        }
      }else if(mode=="fresh"){
        if(!step){flat.reserve(n+16*batch);for(auto [k,v]:keys) flat.push_back(k);}
        for(auto [k,v]:changes[step]){
          auto pos=std::lower_bound(flat.begin(),flat.end(),k);
          if(step<=16) flat.insert(pos,k);
          else flat.erase(pos);
        }
        total=0;
        for(int k:flat) total+=weight(k);
      }else return 2;
      auto ns=std::chrono::duration_cast<std::chrono::nanoseconds>(std::chrono::steady_clock::now()-t).count();
      std::cout<<total<<" "<<ns<<"\n";
    }
    if(mode=="psac"){
      Keys check;
      ordered(tree.root.value,check);
      if(check!=keys) return 3;
    }
  }
}
