Write a function that matches a string that has an 'a' followed by anything, ending in 'b'.

Your code should pass these tests:

```python
assert text_starta_endb("aabbbb")
assert not text_starta_endb("aabAbbbc")
assert not text_starta_endb("accddbbjjj")
```
