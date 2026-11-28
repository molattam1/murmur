# Run a buyer choice study

Use this workflow when you can reach prospective buyers and want to decide which offer to take to a pilot. A participant picks between actual descriptions with specified prices and can decline both. Their file records a stated choice. A sale, renewal or refund needs separate evidence.

## In the studio

1. Run `murmur serve` and open **Buyer studies** from the studio, or visit `/field` at the same local address. Start with the helmet example and replace the audience, question, offers, currency and prices. All prices and descriptions in the starter are illustrative.
2. Prepare the design and download both files. Keep the JSON design as your analysis copy. Give participants the HTML questionnaire. An organizer can also place the HTML on a static site and share its URL. The studio address on your computer is private.
3. Explain who is running the study, why you are asking, how responses will be used and where to return the file. Participants open the questionnaire in a browser, review their choices, download their answers and return that file through an agreed channel. The questionnaire itself makes no network requests. A hosting or messaging service may keep logs or identify the sender.
4. In the responses view, load the exact design and the returned files. Inspect counts, shares and the held-out comparison when available. Export the report. Keep an unchanged copy of the design and original submissions so someone else can rerun the analysis.

The study, questionnaire, local analysis and downloads work without a model key, paid panel or online service. Recruitment and incentives are up to the organizer. The choice workflow has its own report. The static, dynamic and hyperdynamic simulator continues to use its explicit scenario assumptions.

## From the terminal

```sh
murmur field design examples/helmet-price-test.json --out runs/helmets/design.json
murmur field ballot runs/helmets/design.json --out runs/helmets/questionnaire.html
# Put completed answer files in runs/helmets/responses/ before analyzing.
murmur field analyze runs/helmets/design.json runs/helmets/responses --out runs/helmets/report.json
```

The analysis command accepts individual files or directories. A directory supplies all regular JSON files directly inside it. Keep designs and reports outside the responses directory. With the `--out` option omitted, design and analysis write JSON to stdout. To customize the starter, copy its JSON brief, edit both offers, then run the same commands.

## Design the comparison

The starter crosses two plausible prices for each offer, giving four price combinations. Every participant sees all four questions with the same wording. Question and offer order are randomized in the questionnaire, with the opt-out placed last. Cards show both the concrete offer and its price. The starter's numerical columns encode which offer was shown and its price. This model estimates an overall price effect and a separate baseline preference for each offer. Differences like brand, weight and foldability that always occur together are bundled in that preference.

To estimate individual feature effects, write a custom version-1 design using the JSON produced by `field design` as a reference. Give each task a unique ID, each alternative within a task a unique ID, and include an opt-out with ID `none`. The `features` vector on every card must match the top-level feature names. The description must show participants the attributes and prices those numbers encode. Rotate levels independently wherever plausible. Run a comprehension pilot first. Changing wording, options, prices or coding creates a new design fingerprint. Keep its returns in their own study.

Recruit people who face the intended decision. Record how you reached them, the eligibility rule, incentives, how many were invited and how many responded. These details are outside the questionnaire export. The generated participant ID identifies a response session. Re-downloading in the same session preserves it. A new session creates a new ID, so the organizer handles duplicate people and eligibility when those matter.

## Read the results

| Result | Interpretation |
| --- | --- |
| Observed counts and shares | How the submitted sample chose for each exact combination, including opt-outs. Four choices from one person count as one participant and four answers. |
| Observed price differences | For each offer in the starter design, compare its share at its lower and higher price. The same people see both competitor prices at each price of the offer, giving two choices per person in each denominator. The change is the higher-price share minus the lower-price share in percentage points. |
| Insufficient participants | Counts are available immediately. Ten distinct response IDs is the software minimum for a split. At that minimum only two respondents are held out. Plan precision and sample size around the decision. |
| Confounded features | Some numerical columns cannot be separated using the within-task comparisons. Review which attributes always move together. Descriptive counts remain usable. |
| Held-out validation | Split entire participants into training (60%), tuning (20%) and test (20%) groups with fixed seed 42. Fit a regularized conditional logit, tune on validation loss, then compare it with uniform choice and smoothed per-task frequencies learned from training respondents. |
| Share error | For each task, calculate the mean absolute gap between predicted and observed holdout option shares. Average these task errors, in percentage points. Inspect the largest decision-relevant gaps even if the mean is small. |
| Log loss | Score the probability assigned to the choice the participant made. Lower values are better. A model can lose to a simple baseline. The report shows all three results and whether the fit converged. |

This evaluation checks new respondents choosing among the same offers. Estimates for unseen configurations, new audiences and actual orders each need separate tests. No design fingerprint can verify who filled in a file or guarantee honest answers. An error comparison on a handful of buyers is a pilot finding.

## Take the next decision

Write down which offer would advance, what would count as a meaningful gain, and what would make the result inconclusive. Then put the shortlisted offers in front of fresh prospective customers. Count everyone eligible to see the offer as well as paid orders, refunds and the cost to serve. This distinguishes a preference in the questionnaire from a change in contribution per customer reached. The longer research roadmap gives a worked decision and a blinded commercial comparison protocol. [Open research roadmap](OPEN_RESEARCH.md)
