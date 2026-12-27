export const crew = [
  {
    name: "Boots", shape: "hexagon", color: "#ff941c",
    memory: "Leave an hour for lunch. Keep mornings free for design work when possible.",
    routine: "Morning brief", time: "Weekdays at 8 AM",
    chats: [
      {
        title: "Today’s schedule", prompt: "What’s on my calendar today?",
        answer: "You’ve got three things on your calendar today.",
        events: [["9:30 AM", "Team standup"], ["1:00 PM", "Design review"], ["6:00 PM", "Dinner with Alex"]],
        next: "When can I get some design work done?",
        reply: "Try 10 AM to noon. That leaves an hour for lunch before your review.",
      },
      {
        title: "Weekend plans", prompt: "What did Alex suggest for Saturday?",
        answer: "Alex sent two ideas by email. There’s a pottery class at noon and a picnic in the park at four.",
        next: "Ask Scout about the weather.",
        reply: "Scout expects a dry afternoon and rain after six. You could do both and head home before the rain.",
      },
    ],
  },
  {
    name: "Nova", shape: "cat", color: "#ad83fe",
    memory: "Use a friendly tone and keep newsletter subject lines under 45 characters.",
    routine: "Draft roundup", time: "Fridays at 3 PM",
    chats: [
      {
        title: "Newsletter", prompt: "Give my pottery newsletter a better title.",
        answer: "“Fresh from the kiln” feels right for your studio. It’s short enough to read on a phone.",
        next: "Write the opening line too.",
        reply: "After six weeks of glazing, our little blue bowls are finally out of the kiln.",
      },
      {
        title: "Studio hours", prompt: "Can you shorten our opening hours post?",
        answer: "“The studio is open until eight this Friday. Come try the wheel.”",
        next: "Mention that it’s free.",
        reply: "“Try the wheel for free this Friday. We’re here until eight.”",
      },
    ],
  },
  {
    name: "Sprout", shape: "flower", color: "#a7e548",
    memory: "I cook for two. Alex is vegetarian and we both like spicy food.",
    routine: "Weekly menu", time: "Sundays at 9 AM",
    chats: [
      {
        title: "Dinner for two", prompt: "What can I cook with chickpeas and tomatoes?",
        answer: "Make a quick chickpea stew for two. Soften an onion with garlic and cumin, add the tomatoes and chickpeas, then simmer for 15 minutes.",
        next: "Make it a little spicier.",
        reply: "Stir a teaspoon of harissa into the onions before the tomatoes go in. Finish with lemon and yogurt.",
      },
      {
        title: "Market list", prompt: "What’s missing for tonight’s stew?",
        answer: "Your shopping list has chickpeas and tomatoes. You still need an onion, garlic and cumin.",
        next: "Add those to my list.",
        reply: "Added all three to your grocery list in Todoist.",
      },
    ],
  },
  {
    name: "Scout", shape: "ghost", color: "#ff758c",
    memory: "For weekend trips, look for quiet trails that I can reach by train.",
    routine: "Weather check", time: "Saturdays at 7 AM",
    chats: [
      {
        title: "Trail weather", prompt: "Is Saturday a good day for a hike?",
        answer: "The forecast looks clear until 6 PM. Expect 18°C at the trailhead and a breeze on the ridge.",
        next: "When should I head back?",
        reply: "Turn around by 2 PM. You’ll have three hours for the descent and an hour to spare before the rain.",
      },
      {
        title: "Day trip", prompt: "What’s in my notes for the lake trip?",
        answer: "You saved the 8 AM train, the east shore trail and the little bakery by the station.",
        next: "Remind me to pack a picnic at 7 AM tomorrow.",
        reply: "I’ll send you a reminder in this chat tomorrow at 7 AM.",
      },
    ],
  },
  {
    name: "Byte", shape: "robot", color: "#59baff",
    memory: "Group code reviews by project and flag anything that blocks a release.",
    routine: "Review queue", time: "Weekdays at 4 PM",
    chats: [
      {
        title: "Pull requests", prompt: "What needs my review on GitHub?",
        answer: "Two pull requests are waiting. The mobile app has a fix for offline drafts. The website has a new pricing page.",
        next: "Which one should I review first?",
        reply: "Start with offline drafts. The team marked that fix as a blocker for tomorrow’s mobile release.",
      },
      {
        title: "Changelog", prompt: "What changed in the app this week?",
        answer: "The team added offline drafts and fixed a crash when reopening a long thread.",
        next: "Ask Nova to write the release notes.",
        reply: "Nova suggests “Keep writing on the train. Your drafts now save offline, and long threads open reliably again.”",
      },
    ],
  },
];
