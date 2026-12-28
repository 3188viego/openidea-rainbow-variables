// Run with @lezer/java and @lezer/python installed in Node's search path.
const fs=require('node:fs');
let result=[];
function sample(lang,marked) {
  const group=[];
  const src=marked.replace(/@(\d+):([\p{L}_][\p{L}\d_]*)/gu,(_,g,name,offset)=>{
    group.push([name,g,offset-(group.loss||0)]);group.loss=(group.loss||0)+g.length+2; return name;
  });
  const pos=i=>{let prefix=src.slice(0,i).split('\n');return [prefix.length-1,prefix.at(-1).length]};
  const stack=[],nodes=[];
  require('@lezer/'+lang).parser.parse(src).iterate({enter(n){
    nodes.push([n.name,stack.at(-1)??-1,...pos(n.from),...pos(n.to)]);stack.push(nodes.length-1);
  },leave(){stack.pop()}});
  result.push(lang+'\n'+src+'\n---\n'+nodes.map(n=>n.join('\t')).join('\n')+'\n---\n'+group.map(([name,g,i])=>[g,...pos(i),...pos(i+name.length)].join('\t')).join('\n'));
}
sample("java",`class Total {
 int value;
 void add(int @1:value, String @2:label) {
   this.value = @1:value;
   int @3:count = @1:value, @4:sum = @3:count;
   String @5:中文 = "🚀 count"; @4:sum += @5:中文.length();
   if (@3:count > 0) { int @6:extra = @4:sum; log(@6:extra, @2:label); }
   // count value sum
   System.out.println(@4:sum);
 }
}`);
sample("java",`class App {
 void run(List<String> @1:names) {
   for (String @2:name : @1:names) { print(@2:name); }
   for (int @3:i = 0; @3:i < @1:names.size(); @3:i++) { print(@1:names.get(@3:i)); }
   @1:names.forEach(@4:x -> print(@4:x, @1:names));
   try { foo(); } catch (Exception @5:err) { @5:err.printStackTrace(); }
 }
}`);
sample("python",`class T:
    def run(self, @1:value: int, @2:count=2):
        self.value = @1:value
        @3:items, @4:result = [], @1:value
        for @5:i, @6:item in enumerate(@3:items):
            @4:result += @5:i + @6:item
        print("🚀", @4:result, count=@2:count)
        return f"count {@2:count} {@4:result}"`);
sample("python",`def outer(@1:x, @2:y):
    @3:z = @1:x + @2:y
    def inner(@4:x):
        return @4:x + @3:z
    return inner(@1:x) + @3:z`);
sample("python",`def square(@1:items, @2:x):
    @3:values = [@4:x * @4:x for @4:x in @1:items]
    return @2:x + sum(@3:values)`);
sample("python",`def many():
    `+Array.from({length:16},(_,i)=>'@'+i+':name'+i+' = '+i).join('\n    '));
fs.writeFileSync('src/samples.txt',result.join('\n===\n'));
