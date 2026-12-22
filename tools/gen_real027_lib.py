import json, copy
src=json.load(open(r'D:\deepseek\legado-kindle\dist\real-verify-library.json',encoding='utf-8'))
base=src[0]
titles=['realtest 真机测试','三体','地球往事','黑暗森林','死神永生','超长书名测试用于验证四列网格省略号显示是否正常','The Great Gatsby','短名']
authors=['真机验证','刘慈欣','刘慈欣','刘慈欣','刘慈欣','一位名字特别长的作者','F. Scott Fitzgerald','']
out=[]
for i in range(8):
    b=copy.deepcopy(base)
    b['id']=base['id'] if i==0 else f'real027{i:012d}'
    b['title']=titles[i]
    b['author']=authors[i]
    b['chapter_count']=5+i*17
    b['progress']={'chapter': min(i*2, b['chapter_count']-1), 'char_offset':0} if i else {'chapter':0,'char_offset':0}
    b['last_read']=1797601234-i*20
    if i==0:
        b['last_read']=1797601300
    out.append(b)
json.dump(out, open(r'D:\deepseek\legado-kindle\dist\real-027-library.json','w',encoding='utf-8'), ensure_ascii=False, indent=2)
print('wrote', len(out))
